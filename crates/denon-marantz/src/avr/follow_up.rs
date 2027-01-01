//! Reads the values that a command over HTTP changed. A command over HTTP
//! gets no answer, so the state does not change by itself.

use std::sync::Arc;
#[cfg(feature = "telnet")]
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::time::Duration;

use bytes::Bytes;
use denon_marantz_proto::appcommand::{self, Definition, Endpoint, SettingsPart};
use denon_marantz_proto::telnet::QueryGroup;
use denon_marantz_proto::{Brand, PlayingKind, State, TUNER_STATUS_PATH, TunerPage, Zone};
use denon_marantz_shared::time;
#[cfg(feature = "telnet")]
use tokio::sync::watch;
use tokio::sync::{broadcast, mpsc};
use tokio::time::{Instant, timeout, timeout_at};
use tracing::Instrument;

use super::{
    Asked0300, Info, Missing, UpdateMethod, definitions_body, read_appcommand, read_page_into,
    read_settings_request, read_status_pages,
};
use crate::channels::Channels;
use crate::command::{AtomicReadBits, ReadBits, Reads};
use crate::error::{ConfigRule, Error};
use crate::http::HttpClient;
#[cfg(feature = "telnet")]
use crate::telnet::{Telnet, TelnetStatus};

/// When the values that a command over HTTP changed are read.
///
/// The read waits until no command came for `quiet`, so a key that is held
/// down causes one read, not one for each command. It does not wait longer
/// than `longest_wait` after the first command that is taken for a read, so
/// a read also becomes due while commands keep coming. It then runs in the
/// next gap between two commands, see the next paragraph. The read has only
/// the values that the command changed: for example the volume and mute for
/// a volume command. The wait also ends when a late value is due; the
/// values of the commands are read with it.
///
/// The requests of a read wait while a command over HTTP waits or runs, see
/// [`Avr::http_send`](crate::Avr::http_send). This wait has no time limit
/// and is not part of `longest_wait`. So a read runs in the gap between two
/// commands. No read runs while each new command is sent before the command
/// before it has ended.
///
/// The receiver shows a new power state, source or sound mode late in its
/// answers, up to a few seconds. So these are read again every `retry_every`,
/// until a read shows a change, but not more than `retries` times after the
/// read for the last command for that value. Such a read is not held back by
/// commands for other values.
///
/// A source command of the main zone also reads the sound mode, because the
/// receiver keeps a sound mode for each source. That sound mode is read with
/// the source, until a read shows the new source. The fast settings of
/// `AppCommand0300.xml` that are read for a source or sound mode command are
/// read again with it in the same way, because the receiver shows them late
/// too.
///
/// Start from `FollowUpRead::default()` and set the fields you need:
///
/// ```
/// use denon_marantz::FollowUpRead;
///
/// let mut config = FollowUpRead::default();
/// config.retries = 1;
/// assert!(config.check().is_ok());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct FollowUpRead {
    /// Time without a command before the read.
    pub quiet: Duration,
    /// Longest time between the first command and the read. The time starts
    /// when the first command is taken for a read: a command that comes
    /// during a read starts it when that read ends.
    pub longest_wait: Duration,
    /// Time between the reads of the power state, the source and the sound
    /// mode, until one shows a change.
    pub retry_every: Duration,
    /// The most reads of these values that follow the read for the last
    /// command for that value.
    pub retries: u8,
}

impl Default for FollowUpRead {
    fn default() -> Self {
        Self {
            quiet: Duration::from_millis(500),
            longest_wait: Duration::from_secs(2),
            retry_every: Duration::from_millis(1500),
            retries: 3,
        }
    }
}

impl FollowUpRead {
    /// Checks the settings. [`AvrBuilder::connect`](crate::AvrBuilder::connect)
    /// does this too.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] if a setting is not valid. The
    /// [`ConfigRule`](crate::ConfigRule) in it names the broken rule.
    pub const fn check(&self) -> Result<(), Error> {
        if self.quiet.is_zero() || self.longest_wait.is_zero() || self.retry_every.is_zero() {
            return Err(Error::InvalidConfig(ConfigRule::FollowUpZeroTime));
        }
        Ok(())
    }
}

/// The queries for one kind of value.
const POWER: [Definition; 1] = [appcommand::GET_ALL_ZONE_POWER_STATUS];
const VOLUME: [Definition; 2] = [
    appcommand::GET_ALL_ZONE_VOLUME,
    appcommand::GET_ALL_ZONE_MUTE_STATUS,
];
const SOURCE: [Definition; 1] = [appcommand::GET_ALL_ZONE_SOURCE];
const SOUND_MODE: [Definition; 1] = [appcommand::GET_SURROUND_MODE_STATUS];
const DEVICE: [Definition; 3] = [
    appcommand::GET_AUTO_STANDBY,
    appcommand::GET_DIMMER,
    appcommand::GET_ECO,
];
const TONE: [Definition; 1] = [appcommand::GET_TONE_CONTROL];
const AUDYSSEY: [Definition; 1] = [appcommand::GET_AUDYSSEY];
const HDMI_OUTPUT: [Definition; 1] = [appcommand::GET_OUTPUT_SETTINGS];

/// What the worker needs to read.
struct Reader {
    http: HttpClient,
    channels: Channels,
    zones: Box<[Zone]>,
    method: UpdateMethod,
    /// The receiver gets `GetAudyssey`, see `appcommand0300_commands`.
    audyssey: bool,
    /// The receiver gets `GetOutputSettings`, see `appcommand0300_commands`.
    hdmi_output: bool,
    /// The settings requests, with their number of commands, for
    /// [`Reads::Settings`] and [`Reads::SlowSettings`].
    settings: [(Reads, Option<(Bytes, usize)>); 2],
    missing: Arc<Missing>,
    #[cfg(feature = "telnet")]
    telnet: watch::Receiver<TelnetStatus>,
    brand: Brand,
    /// The groups that telnet asks for after a connect. None without telnet.
    telnet_groups: &'static [QueryGroup],
    /// The flag of `Telnet::forget_values`.
    #[cfg(feature = "telnet")]
    forget: Arc<AtomicBool>,
}

impl Reader {
    /// Telnet is open, so the receiver reports the changes itself.
    // Without telnet it is always false.
    #[cfg_attr(
        not(feature = "telnet"),
        allow(
            clippy::missing_const_for_fn,
            clippy::unused_self,
            reason = "the body uses `self` only with the `telnet` feature"
        )
    )]
    fn telnet_open(&self) -> bool {
        #[cfg(feature = "telnet")]
        return self.telnet.borrow().is_connected();
        #[cfg(not(feature = "telnet"))]
        false
    }

    /// After a read set values while telnet was open, the next telnet event
    /// with the old value is a real change.
    #[cfg_attr(
        not(feature = "telnet"),
        allow(
            clippy::missing_const_for_fn,
            clippy::unused_self,
            reason = "the body uses `self` only with the `telnet` feature"
        )
    )]
    fn forget_telnet_values(&self) {
        #[cfg(feature = "telnet")]
        self.forget.store(true, Ordering::Relaxed);
    }
}

/// A request for one kind of value.
struct Request {
    reads: Reads,
    endpoint: Endpoint,
    commands: &'static [Definition],
    body: Bytes,
}

impl Request {
    fn new(reads: Reads, commands: &'static [Definition]) -> Result<Self, Error> {
        Self::on(Endpoint::AppCommand, reads, commands)
    }

    fn on(
        endpoint: Endpoint,
        reads: Reads,
        commands: &'static [Definition],
    ) -> Result<Self, Error> {
        Ok(Self {
            reads,
            endpoint,
            commands,
            body: definitions_body(commands)?,
        })
    }

    /// A receiver can answer blank Audyssey values or a blank HDMI output,
    /// which would clear the values that telnet reported.
    const fn can_undo_telnet(&self) -> bool {
        matches!(self.reads, Reads::Audyssey | Reads::HdmiOutput)
    }

    /// Whether to send the request: the receiver answers it, as far as is
    /// known, and the answer does not undo what telnet reported.
    fn useful(&self, reader: &Reader) -> bool {
        match self.reads {
            Reads::Tone => !reader.missing.tone_control.load(Ordering::Relaxed),
            _ if self.can_undo_telnet() => {
                !reader.missing.appcommand0300.load(Ordering::Relaxed) && !reader.telnet_open()
            }
            _ => true,
        }
    }
}

/// Collects what commands over HTTP changed.
#[derive(Debug)]
pub(super) struct FollowUp {
    /// The kinds of values that the task has not taken yet. All commands
    /// share this one value, so its size does not grow with their number.
    wanted: Arc<AtomicReadBits>,
    /// Wakes the task. It holds one wake at most, which is enough: the
    /// values are in `wanted`.
    wake: mpsc::Sender<()>,
}

/// The side of the task: takes what [`FollowUp::note`] collected.
struct Queue {
    wanted: Arc<AtomicReadBits>,
    wake: mpsc::Receiver<()>,
}

impl Queue {
    /// Waits for a command, and returns the kinds of values of all commands
    /// since the last call. `None` when the [`FollowUp`] is dropped and
    /// nothing is left to take.
    async fn recv(&mut self) -> Option<ReadBits> {
        loop {
            self.wake.recv().await?;
            let bits = self.wanted.swap(0, Ordering::SeqCst);
            // The values of a wake can be taken with the wake before it.
            if bits != 0 {
                return Some(bits);
            }
        }
    }
}

impl FollowUp {
    /// Starts the task, if there is a setting. It ends when this value is
    /// dropped.
    pub(super) fn start(
        config: Option<FollowUpRead>,
        http: &HttpClient,
        channels: &Channels,
        info: &Info,
        missing: &Arc<Missing>,
        asked0300: Asked0300<'_>,
        #[cfg(feature = "telnet")] telnet: &Telnet,
    ) -> Result<Option<Self>, Error> {
        let Some(config) = config else {
            return Ok(None);
        };
        let reader = Reader {
            // The read is for the commands, so it does not wait for the pause
            // after them. It runs between the commands of a key that is held.
            http: http.without_pause(),
            channels: channels.clone(),
            zones: info.zones.clone().into_boxed_slice(),
            method: info.update_method,
            audyssey: asked0300.commands.contains(&appcommand::GET_AUDYSSEY),
            hdmi_output: asked0300
                .commands
                .contains(&appcommand::GET_OUTPUT_SETTINGS),
            settings: [
                (Reads::Settings, asked0300.settings.get(SettingsPart::Fast)),
                (
                    Reads::SlowSettings,
                    asked0300.settings.get(SettingsPart::Slow),
                ),
            ],
            missing: Arc::clone(missing),
            #[cfg(feature = "telnet")]
            telnet: telnet.watch_status(),
            brand: info.brand,
            #[cfg(feature = "telnet")]
            telnet_groups: telnet.query_groups(),
            #[cfg(not(feature = "telnet"))]
            telnet_groups: &[],
            #[cfg(feature = "telnet")]
            forget: telnet.forget_flag(),
        };
        Self::spawn(config, reader).map(Some)
    }

    fn spawn(config: FollowUpRead, reader: Reader) -> Result<Self, Error> {
        let requests = match reader.method {
            UpdateMethod::AppCommand => {
                let mut requests = vec![
                    Request::new(Reads::Power, &POWER)?,
                    Request::new(Reads::Volume, &VOLUME)?,
                    Request::new(Reads::Source, &SOURCE)?,
                    Request::new(Reads::SoundMode, &SOUND_MODE)?,
                    Request::new(Reads::Device, &DEVICE)?,
                    Request::new(Reads::Tone, &TONE)?,
                ];
                // A receiver can fail a request with a query that it does not know.
                if reader.audyssey {
                    requests.push(Request::on(
                        Endpoint::AppCommand0300,
                        Reads::Audyssey,
                        &AUDYSSEY,
                    )?);
                }
                if reader.hdmi_output {
                    requests.push(Request::on(
                        Endpoint::AppCommand0300,
                        Reads::HdmiOutput,
                        &HDMI_OUTPUT,
                    )?);
                }
                requests
            }
            UpdateMethod::StatusPages => Vec::new(),
        };
        let (follow_up, queue) = Self::channel();
        let span = reader.http.span().clone();
        tokio::spawn(run(config, reader, requests, queue).instrument(span));
        Ok(follow_up)
    }

    /// A `FollowUp` and the queue that takes what it collects.
    fn channel() -> (Self, Queue) {
        let wanted = Arc::new(AtomicReadBits::new(0));
        let (wake, woken) = mpsc::channel(1);
        let queue = Queue {
            wanted: Arc::clone(&wanted),
            wake: woken,
        };
        (Self { wanted, wake }, queue)
    }

    /// Says that a command changed these kinds of values.
    pub(super) fn note(&self, reads: ReadBits) {
        if reads != 0 {
            // `SeqCst`: the task must see these values when the wake below
            // is refused.
            self.wanted.fetch_or(reads, Ordering::SeqCst);
            // There is an error if a wake already waits: that wake takes
            // these values too. There is also an error if the task ended:
            // then nothing is read.
            let _ = self.wake.try_send(());
        }
    }
}

/// The late values that later reads still look for.
#[derive(Default)]
struct Retries {
    /// For each of [`Reads::SLOW`] that is looked for: the time of its next
    /// read, and how many reads it has left.
    slots: [Option<(Instant, u8)>; Reads::SLOW.len()],
    /// For each of [`Reads::SLOW`]: what is read with it, but not looked
    /// for, see [`read_with`]. A read of these never counts as seen.
    also: [ReadBits; Reads::SLOW.len()],
}

impl Retries {
    /// The time of the next read. `None` if nothing is looked for.
    fn next(&self) -> Option<Instant> {
        self.slots.iter().flatten().map(|(at, _)| *at).min()
    }

    /// The values whose next read is due at `now`.
    fn due(&self, now: Instant) -> ReadBits {
        let mut due = 0;
        for (slot, kind) in self.slots.iter().zip(Reads::SLOW) {
            if slot.is_some_and(|(at, _)| at <= now) {
                due |= kind.bit();
            }
        }
        due
    }

    /// What is read with the values `due`.
    fn also(&self, due: ReadBits) -> ReadBits {
        let mut also = 0;
        for (with, kind) in self.also.iter().zip(Reads::SLOW) {
            if due & kind.bit() != 0 {
                also |= with;
            }
        }
        also
    }

    /// Stops looking for the values `seen`, which changed during a read,
    /// also a read that was not made for them.
    fn forget(&mut self, seen: ReadBits) {
        let slots = self.slots.iter_mut().zip(&mut self.also);
        for ((slot, also), kind) in slots.zip(Reads::SLOW) {
            if seen & kind.bit() != 0 {
                *slot = None;
                *also = 0;
            }
        }
    }

    /// Notes a read of the values `read`, where `unseen` did not change.
    /// `commanded` is the part of `read` that commands asked for since the
    /// last read. A value that the read showed is not looked for again. A
    /// commanded value that it did not show gets `config.retries` reads. A
    /// value that was only read again has one read less. A value that was
    /// not read keeps its time and its reads.
    fn after_read(
        &mut self,
        read: ReadBits,
        unseen: ReadBits,
        commanded: ReadBits,
        config: &FollowUpRead,
    ) {
        let at = time::from_now(config.retry_every);
        let slots = self.slots.iter_mut().zip(&mut self.also);
        for ((slot, also), kind) in slots.zip(Reads::SLOW) {
            let bit = kind.bit();
            if read & bit == 0 {
                continue;
            }
            let left = if unseen & bit == 0 {
                0
            } else if commanded & bit != 0 {
                config.retries
            } else {
                slot.map_or(0, |(_, left)| left.saturating_sub(1))
            };
            *slot = (left > 0).then_some((at, left));
            *also = if slot.is_some() {
                *also | read_with(kind, commanded)
            } else {
                0
            };
        }
    }
}

async fn run(config: FollowUpRead, reader: Reader, requests: Vec<Request>, mut queue: Queue) {
    let mut retries = Retries::default();
    loop {
        let first = if let Some(at) = retries.next() {
            if let Ok(bits) = timeout_at(at, queue.recv()).await {
                bits
            } else {
                let wanted = retries.due(Instant::now());
                tracing::debug!(wanted, "read again over HTTP");
                let also = retries.also(wanted);
                let (unseen, seen) = read_until_seen(&reader, &requests, wanted | also).await;
                retries.forget(seen);
                retries.after_read(wanted, unseen, 0, &config);
                continue;
            }
        } else {
            queue.recv().await
        };
        let Some(first) = first else {
            return;
        };
        let mut wanted = first;
        let started = Instant::now();
        loop {
            let mut wait = config
                .quiet
                .min(config.longest_wait.saturating_sub(started.elapsed()));
            // Commands that keep coming must not delay a value that is
            // looked for: the wait ends when its read is due.
            if let Some(at) = retries.next() {
                wait = wait.min(at.saturating_duration_since(Instant::now()));
            }
            if wait.is_zero() {
                break;
            }
            match timeout(wait, queue.recv()).await {
                Ok(Some(bits)) => wanted |= bits,
                // The `Avr` is dropped: nobody reads the state.
                Ok(None) => return,
                Err(_) => break,
            }
        }
        // The values that are due are read with the new ones.
        let due = retries.due(Instant::now());
        let also = retries.also(due);
        tracing::debug!(wanted, due, "read after commands over HTTP");
        let (unseen, seen) = read_until_seen(&reader, &requests, wanted | due | also).await;
        retries.forget(seen);
        retries.after_read(wanted | due, unseen, wanted, &config);
    }
}

/// The part of `commanded` that is read again with each read of `kind`,
/// until that read shows a change. 0 if `commanded` does not have `kind`.
///
/// The receiver shows the settings of a new sound mode late too, and it
/// keeps a sound mode for each source. So the fast settings are read with
/// the sound mode and with the source, and the sound mode of a source
/// command with the source. A settings command alone does not make them
/// read again.
const fn read_with(kind: Reads, commanded: ReadBits) -> ReadBits {
    if commanded & kind.bit() == 0 {
        return 0;
    }
    match kind {
        Reads::Source => commanded & (Reads::Settings.bit() | Reads::SourceSoundMode.bit()),
        Reads::SoundMode => commanded & Reads::Settings.bit(),
        _ => 0,
    }
}

/// Reads, and returns the part of `wanted` that the read did not change,
/// and the values that changed during the read. Only the late values are
/// checked: the caller ignores the other bits of the first value.
async fn read_until_seen(
    reader: &Reader,
    requests: &[Request],
    wanted: ReadBits,
) -> (ReadBits, ReadBits) {
    let mut changes = reader.channels.subscribe_changes();
    if let Err(error) = read(reader, requests, wanted).await {
        tracing::debug!(%error, "the read after a command failed");
        return (wanted, 0);
    }
    let mut seen = 0;
    loop {
        match changes.try_recv() {
            Ok(change) => seen |= Reads::of_setting(change.setting),
            // Changes were lost: all that was read counts as seen.
            Err(broadcast::error::TryRecvError::Lagged(_)) => seen |= with_sound_mode(wanted),
            Err(_) => break,
        }
    }
    (wanted & !seen, seen)
}

/// `wanted` with the sound mode, if it has the sound mode of a source
/// command, which is read as any sound mode.
const fn with_sound_mode(wanted: ReadBits) -> ReadBits {
    if wanted & Reads::SourceSoundMode.bit() == 0 {
        wanted
    } else {
        wanted | Reads::SoundMode.bit()
    }
}

async fn read(reader: &Reader, requests: &[Request], wanted: ReadBits) -> Result<(), Error> {
    let wanted = with_sound_mode(wanted);
    let mut result = Ok(());
    if reader.method == UpdateMethod::StatusPages {
        let not_on_pages = Reads::Tone.bit()
            | Reads::Audyssey.bit()
            | Reads::Tuner.bit()
            | Reads::HdmiOutput.bit()
            | Reads::Settings.bit()
            | Reads::SlowSettings.bit();
        if wanted & !not_on_pages != 0 {
            result = read_status_pages(&reader.http, &reader.channels, &reader.zones).await;
        }
    } else {
        for request in requests
            .iter()
            .filter(|r| wanted & r.reads.bit() != 0 && r.useful(reader))
        {
            let read = read_request(reader, request).await;
            if let Err(error) = &read {
                note_missing(reader, requests, request.reads, error).await;
            }
            result = result.and(read);
        }
        // Telnet reports these settings itself. A failed read of them is
        // only logged, so that it does not make the other values count as
        // not seen.
        for (reads, request) in &reader.settings {
            let Some((body, count)) = request else {
                continue;
            };
            if wanted & reads.bit() == 0 || reader.telnet_open() {
                continue;
            }
            let read = read_settings_request(
                &reader.http,
                &reader.channels,
                (body.clone(), *count),
                reader.brand,
                reader.telnet_groups,
                || reader.telnet_open(),
                || reader.forget_telnet_values(),
            )
            .await;
            if let Err(error) = read {
                tracing::debug!(%error, "the settings after a command were not read");
            }
        }
    }
    // A receiver without the page must not make the other values count as
    // not seen.
    if wanted & Reads::Tuner.bit() != 0
        && let Err(error) = read_tuner_page(reader).await
    {
        tracing::debug!(%error, "the tuner page after a command was not read");
    }
    result
}

async fn read_request(reader: &Reader, request: &Request) -> Result<(), Error> {
    read_appcommand(
        &reader.http,
        &reader.channels,
        &reader.zones,
        request.endpoint,
        request.commands,
        request.body.clone(),
        // Telnet can open while the request runs.
        || request.can_undo_telnet() && reader.telnet_open(),
    )
    .await
}

/// Notes a read that the receiver does not answer, so that it is not sent
/// again. `requests` are all requests of the reader.
async fn note_missing(reader: &Reader, requests: &[Request], reads: Reads, error: &Error) {
    let missing = &reader.missing;
    match reads {
        // Only a missing file means that the receiver does not have it.
        Reads::Audyssey | Reads::HdmiOutput
            if matches!(error, Error::Status { status: 404, .. }) =>
        {
            missing.appcommand0300.store(true, Ordering::Relaxed);
        }
        // As in the update: tone control counts as missing only if the
        // receiver answers a request without it. The power request is the
        // smallest one to the same file.
        Reads::Tone if missing.may_lack_tone_control(error) => {
            let Some(power) = requests.iter().find(|r| r.reads == Reads::Power) else {
                return;
            };
            if read_request(reader, power).await.is_ok() {
                tracing::debug!("tone control is left out of the reads after commands");
                missing.tone_control.store(true, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Reads the band and the frequency, if the main zone plays the tuner. The
/// page has no values for another source.
async fn read_tuner_page(reader: &Reader) -> Result<(), Error> {
    if reader.channels.read(State::main_playing_kind) != Some(PlayingKind::Tuner) {
        return Ok(());
    }
    read_page_into(
        &reader.http,
        &reader.channels,
        TUNER_STATUS_PATH,
        TunerPage::parse,
        State::apply_tuner_page,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_time_is_rejected() {
        let default = FollowUpRead::default();
        assert!(default.check().is_ok());
        for config in [
            FollowUpRead {
                quiet: Duration::ZERO,
                ..default
            },
            FollowUpRead {
                longest_wait: Duration::ZERO,
                ..default
            },
            FollowUpRead {
                retry_every: Duration::ZERO,
                ..default
            },
        ] {
            assert!(matches!(
                config.check(),
                Err(Error::InvalidConfig(ConfigRule::FollowUpZeroTime))
            ));
        }
    }

    #[tokio::test(start_paused = true)]
    async fn commands_before_a_read_are_merged_into_one_value() {
        let (power, source, volume) =
            (Reads::Power.bit(), Reads::Source.bit(), Reads::Volume.bit());
        let (follow_up, mut queue) = FollowUp::channel();
        for _ in 0..1000 {
            follow_up.note(power);
            follow_up.note(volume);
            follow_up.note(0);
        }
        follow_up.note(source);
        // The time is paused, so a wait that runs to its end costs no real
        // time.
        let wait = Duration::from_secs(3600);
        let all = timeout(wait, queue.recv()).await;
        assert_eq!(all, Ok(Some(power | volume | source)));
        // Nothing is left of them.
        assert!(timeout(wait, queue.recv()).await.is_err());
        follow_up.note(volume);
        assert_eq!(timeout(wait, queue.recv()).await, Ok(Some(volume)));
        // A wake without values is skipped, and the queue ends with the
        // `FollowUp`.
        follow_up.wake.try_send(()).unwrap();
        drop(follow_up);
        assert_eq!(timeout(wait, queue.recv()).await, Ok(None));
        // Values that wait when the `FollowUp` is dropped are still taken.
        let (follow_up, mut queue) = FollowUp::channel();
        follow_up.note(power);
        drop(follow_up);
        assert_eq!(timeout(wait, queue.recv()).await, Ok(Some(power)));
        assert_eq!(timeout(wait, queue.recv()).await, Ok(None));
    }

    #[test]
    fn a_value_that_a_read_showed_is_not_looked_for_again() {
        let config = FollowUpRead::default();
        let (power, source, volume) =
            (Reads::Power.bit(), Reads::Source.bit(), Reads::Volume.bit());
        let far = Instant::now() + Duration::from_secs(3600);
        let mut retries = Retries::default();
        assert!(retries.next().is_none());
        // A read after a source command shows nothing: it is looked for.
        retries.after_read(source, source, source, &config);
        assert_eq!(retries.due(far), source);
        // A new read of the source shows a change.
        retries.after_read(source, 0, 0, &config);
        assert!(retries.next().is_none());
        // A value that is not late is never looked for again.
        retries.after_read(volume | power, volume | power, volume | power, &config);
        assert_eq!(retries.due(far), power);
    }

    #[test]
    fn a_read_for_a_new_command_keeps_the_time_and_the_reads_of_the_others() {
        let config = FollowUpRead::default();
        let (power, source, volume) =
            (Reads::Power.bit(), Reads::Source.bit(), Reads::Volume.bit());
        let mut retries = Retries::default();
        retries.after_read(power, power, power, &config);
        let power_slot = retries.slots[0];
        assert_eq!(power_slot.map(|(_, left)| left), Some(config.retries));
        // The power is not due, so the read for a volume command leaves it.
        assert_eq!(retries.due(Instant::now()), 0);
        retries.after_read(volume, volume, volume, &config);
        assert_eq!(retries.slots[0], power_slot);
        // A source command does not change it either, and the source gets
        // its own reads.
        retries.after_read(source, source, source, &config);
        assert_eq!(retries.slots[0], power_slot);
        assert_eq!(retries.slots[1].map(|(_, left)| left), Some(config.retries));
        assert_eq!(retries.next(), power_slot.map(|(at, _)| at));
    }

    #[test]
    fn a_value_is_read_again_only_as_often_as_set() {
        let config = FollowUpRead {
            retries: 2,
            ..FollowUpRead::default()
        };
        let power = Reads::Power.bit();
        let mut retries = Retries::default();
        retries.after_read(power, power, power, &config);
        retries.after_read(power, power, 0, &config);
        assert_eq!(retries.slots[0].map(|(_, left)| left), Some(1));
        retries.after_read(power, power, 0, &config);
        assert!(retries.next().is_none());
        // A new command for the same value starts the reads again.
        retries.after_read(power, power, power, &config);
        assert_eq!(retries.slots[0].map(|(_, left)| left), Some(2));
        // No read again with no retries.
        let none = FollowUpRead {
            retries: 0,
            ..FollowUpRead::default()
        };
        let mut retries = Retries::default();
        retries.after_read(power, power, power, &none);
        assert!(retries.next().is_none());
    }

    #[test]
    fn the_settings_are_read_again_while_a_value_is_looked_for() {
        let config = FollowUpRead::default();
        let (sound_mode, settings) = (Reads::SoundMode.bit(), Reads::Settings.bit());
        let far = Instant::now() + Duration::from_secs(3600);
        let mut retries = Retries::default();
        retries.after_read(
            sound_mode | settings,
            sound_mode | settings,
            sound_mode | settings,
            &config,
        );
        assert_eq!(retries.also(retries.due(far)), settings);
        retries.after_read(sound_mode, 0, 0, &config);
        assert_eq!(retries.also(ReadBits::MAX), 0);
    }

    #[test]
    fn the_sound_mode_of_a_source_command_is_read_until_the_source_is_seen() {
        let config = FollowUpRead::default();
        let (source, sound_mode) = (Reads::Source.bit(), Reads::SoundMode.bit());
        let (with_source, settings) = (Reads::SourceSoundMode.bit(), Reads::Settings.bit());
        let far = Instant::now() + Duration::from_secs(3600);
        let commanded = source | with_source | settings;
        let mut retries = Retries::default();
        // The source did not change: its next read has the sound mode and
        // the settings too, but the sound mode is not looked for.
        retries.after_read(commanded, commanded, commanded, &config);
        assert_eq!(retries.due(far), source);
        assert_eq!(retries.also(source), with_source | settings);
        // A sound mode command at that time has its own reads, and the read
        // of the power has nothing with it.
        retries.after_read(sound_mode, sound_mode, sound_mode, &config);
        assert_eq!(retries.due(far), source | sound_mode);
        assert_eq!(retries.also(sound_mode | Reads::Power.bit()), 0);
        // The source is seen: nothing is read with it again.
        retries.after_read(source, 0, 0, &config);
        assert_eq!(retries.due(far), sound_mode);
        assert_eq!(retries.also(ReadBits::MAX), 0);
        // A source that the first read shows leaves nothing to read.
        let mut retries = Retries::default();
        retries.after_read(commanded, with_source | settings, commanded, &config);
        assert!(retries.next().is_none());
        assert_eq!(retries.also(ReadBits::MAX), 0);
    }

    #[test]
    fn a_value_that_another_read_showed_is_not_looked_for_again() {
        let config = FollowUpRead::default();
        let (source, sound_mode) = (Reads::Source.bit(), Reads::SoundMode.bit());
        let (with_source, settings) = (Reads::SourceSoundMode.bit(), Reads::Settings.bit());
        let far = Instant::now() + Duration::from_secs(3600);
        let mut retries = Retries::default();
        // A sound mode command: the sound mode and the settings with it are
        // looked for.
        let commanded = sound_mode | settings;
        retries.after_read(commanded, commanded, commanded, &config);
        assert_eq!(retries.due(far), sound_mode);
        // The read for a source command shows the new sound mode.
        let commanded = source | with_source;
        retries.forget(sound_mode);
        retries.after_read(commanded, commanded, commanded, &config);
        assert_eq!(retries.due(far), source);
        assert_eq!(retries.also(ReadBits::MAX), with_source);
        // A value that was not seen stays.
        retries.forget(Reads::Volume.bit() | sound_mode);
        assert_eq!(retries.due(far), source);
    }

    #[test]
    fn settings_are_read_again_only_with_a_sound_mode_or_source() {
        let settings = Reads::Settings.bit();
        let (source, sound_mode) = (Reads::Source.bit(), Reads::SoundMode.bit());
        let with_source = Reads::SourceSoundMode.bit();
        assert_eq!(read_with(Reads::SoundMode, sound_mode | settings), settings);
        assert_eq!(
            read_with(Reads::Source, source | with_source | settings),
            with_source | settings
        );
        assert_eq!(read_with(Reads::Source, source), 0);
        // The value itself must be commanded.
        assert_eq!(read_with(Reads::Source, sound_mode | settings), 0);
        assert_eq!(read_with(Reads::SoundMode, source | settings), 0);
        assert_eq!(read_with(Reads::Power, Reads::Power.bit() | settings), 0);
    }

    #[cfg(feature = "telnet")]
    #[tokio::test]
    async fn audyssey_and_hdmi_output_are_not_read_while_telnet_is_open() {
        use crate::avr::MissingSources;
        use crate::http::HttpConfig;
        use denon_marantz_proto::ReceiverType;

        let (status, telnet) = watch::channel(TelnetStatus::Disconnected);
        let reader = Reader {
            http: HttpClient::new("127.0.0.1", 80, HttpConfig::default()).unwrap(),
            channels: Channels::new(State::new(true)),
            zones: Box::new([Zone::Main]),
            method: UpdateMethod::AppCommand,
            audyssey: true,
            hdmi_output: true,
            settings: [(Reads::Settings, None), (Reads::SlowSettings, None)],
            missing: Arc::new(Missing::new(
                ReceiverType::AvrX2016,
                None,
                false,
                MissingSources::default(),
            )),
            telnet,
            brand: Brand::Denon,
            telnet_groups: &[],
            forget: Arc::new(AtomicBool::new(false)),
        };
        let on_0300 = |reads, commands| Request::on(Endpoint::AppCommand0300, reads, commands);
        let audyssey = on_0300(Reads::Audyssey, &AUDYSSEY).unwrap();
        let hdmi_output = on_0300(Reads::HdmiOutput, &HDMI_OUTPUT).unwrap();
        let volume = Request::new(Reads::Volume, &VOLUME).unwrap();
        for request in [&audyssey, &hdmi_output, &volume] {
            assert!(request.useful(&reader), "{:?}", request.reads);
        }
        status.send_replace(TelnetStatus::Connected);
        assert!(!audyssey.useful(&reader));
        assert!(!hdmi_output.useful(&reader));
        assert!(volume.useful(&reader));
    }
}
