//! Finding out on telnet if a receiver has a tuner.

use std::time::Duration;

use denon_marantz_proto::telnet::{LineDecoder, Message};
use denon_marantz_proto::{PlayingKind, State, TunerBands, TunerInfo, Zone};
use denon_marantz_shared::tcp;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;

use crate::avr::tuner_band;
use crate::telnet::TELNET_PORT;

/// The power and source queries, each with its line end.
const START_QUERY_LINES: &str = "PW?\rSI?\r";

/// Queries that a tuner answers: band and frequency.
const TUNER_PROBE_QUERIES: &str = "TMAN?\rTFAN?\r";

/// Queries that an HD Radio tuner answers: band and frequency.
const HD_RADIO_PROBE_QUERIES: &str = "TMHD?\rTFHD?\r";

/// Asks a receiver on telnet if it has a tuner, before an `Avr` exists. Use
/// it when [`Info::tuner`](crate::Info::tuner) is [`TunerInfo::Unknown`].
/// An IPv6 `host` can have brackets or not.
///
/// It opens a short telnet connection and asks for the power and the source.
/// A receiver answers tuner queries only while its source is the tuner, so
/// the source decides:
///
/// - Tuner or HD Radio: [`TunerInfo::Present`]. The probe asks for the band
///   and the frequency, and gives the band of the answer. Without a band or
///   frequency within `timeout`, when the tuner queries cannot be sent, or
///   when the connection ends after the source answer, the bands are empty.
/// - Another source, standby, no answer within `timeout`, or a connection
///   that cannot be opened within `timeout`, that fails when the queries
///   are sent, or that ends before the source answer: [`TunerInfo::Unknown`].
///
/// It never gives [`TunerInfo::Absent`]. Each of the three steps waits up
/// to `timeout`, and each write too. The close of the connection at the end
/// can take up to one second more.
pub async fn probe_tuner(host: &str, timeout: Duration) -> TunerInfo {
    probe_tuner_on(host, TELNET_PORT, timeout).await
}

/// Like [`probe_tuner`], on another port.
pub async fn probe_tuner_on(host: &str, port: u16, timeout: Duration) -> TunerInfo {
    let host = denon_marantz_shared::host::bare(host);
    let Ok(mut stream) = tcp::connect(host, port, timeout).await else {
        return TunerInfo::Unknown;
    };
    let info = probe_stream(&mut stream, timeout).await;
    tcp::close(stream).await;
    info
}

/// The probe on an open connection.
async fn probe_stream(stream: &mut TcpStream, timeout: Duration) -> TunerInfo {
    let mut reader = Reader::default();
    if tcp::write_all(stream, START_QUERY_LINES.as_bytes(), timeout)
        .await
        .is_err()
    {
        return TunerInfo::Unknown;
    }
    let mut power_on = None;
    let start = reader
        .wait(stream, timeout, |line, state| {
            if let Some(value) = line.strip_prefix("PW") {
                power_on = Some(value != "STANDBY");
            }
            if !power_on? {
                return Some(Start::Standby);
            }
            let known = state.zone(Zone::Main).source.is_some();
            known.then(|| Start::Source(state.main_playing_kind()))
        })
        .await;
    let queries = match start {
        Some(Some(Start::Source(Some(PlayingKind::Tuner)))) => TUNER_PROBE_QUERIES,
        Some(Some(Start::Source(Some(PlayingKind::HdRadio)))) => HD_RADIO_PROBE_QUERIES,
        _ => return TunerInfo::Unknown,
    };
    // A tuner line that came with the start answers is an answer too. A
    // tuning mode alone does not end the wait, as the band can follow it.
    let band = match tuner_band(&reader.state.device().tuner) {
        Some(band) => Some(band),
        None if tcp::write_all(stream, queries.as_bytes(), timeout)
            .await
            .is_err() =>
        {
            None
        }
        None => reader
            .wait(stream, timeout, |_, state| {
                tuner_band(&state.device().tuner)
            })
            .await
            .flatten(),
    };
    let bands = TunerBands::default();
    TunerInfo::Present(band.map_or(bands, |band| bands.with(band)))
}

/// The answers to the power and source queries.
enum Start {
    /// The receiver is in standby.
    Standby,
    /// The receiver is on, and its main zone plays this kind of source.
    Source(Option<PlayingKind>),
}

/// Reads lines and applies them to a state.
struct Reader {
    decoder: LineDecoder,
    state: State,
}

impl Default for Reader {
    fn default() -> Self {
        Self {
            decoder: LineDecoder::new(),
            state: State::new(false),
        }
    }
}

impl Reader {
    /// Reads until `found` gives a value for a line and the state after it,
    /// or `timeout` ends. `Some(None)` if the time ends, `None` if the
    /// connection ends.
    async fn wait<T>(
        &mut self,
        stream: &mut TcpStream,
        timeout: Duration,
        mut found: impl FnMut(&str, &State) -> Option<T>,
    ) -> Option<Option<T>> {
        let mut buffer = [0_u8; 512];
        let deadline = tokio::time::Instant::now() + timeout;
        loop {
            let read = tokio::time::timeout_at(deadline, stream.read(&mut buffer)).await;
            let count = match read {
                Err(_) => return Some(None),
                Ok(Ok(0) | Err(_)) => return None,
                Ok(Ok(count)) => count,
            };
            let mut value = None;
            let state = &mut self.state;
            self.decoder.decode(&buffer[..count], |line| {
                if let Some(message) = Message::parse(line) {
                    state.apply_message(&message);
                }
                if value.is_none() {
                    value = found(line, state);
                }
            });
            if value.is_some() {
                return Some(value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use denon_marantz_proto::telnet::{DEVICE_POWER_QUERY, Query};
    use denon_marantz_proto::{Brand, HD_RADIO_QUERIES, TUNER_QUERIES};

    use super::*;

    #[test]
    fn probe_lines_are_known_queries() {
        let lines = |text: &'static str| text.split_terminator('\r').collect::<Vec<_>>();
        let source = Query::Source.text(Brand::Denon);
        assert_eq!(
            lines(START_QUERY_LINES),
            [Some(DEVICE_POWER_QUERY), source].map(Option::unwrap)
        );
        for (probe, known) in [
            (TUNER_PROBE_QUERIES, &TUNER_QUERIES[..]),
            (HD_RADIO_PROBE_QUERIES, &HD_RADIO_QUERIES[..]),
        ] {
            let queries = lines(probe);
            assert_eq!(queries.len(), 2);
            assert!(queries.iter().all(|query| known.contains(query)));
        }
    }
}
