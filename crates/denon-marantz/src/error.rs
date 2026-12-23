//! Errors of the client.

use std::time::Duration;

use denon_marantz_proto::{Toggle, Zone};

type Source = Box<dyn std::error::Error + Send + Sync>;

/// Shows an error and its causes, for example "client error (Connect):
/// Connection refused (os error 61)". A cause with the same text as the one
/// before is left out.
struct Chain<'a>(&'a (dyn std::error::Error + 'static));

impl std::fmt::Display for Chain<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut last = self.0.to_string();
        f.write_str(&last)?;
        let mut cause = self.0.source();
        while let Some(error) = cause {
            let text = error.to_string();
            if text != last {
                write!(f, ": {text}")?;
                last = text;
            }
            cause = error.source();
        }
        Ok(())
    }
}

/// What stops tone control from turning on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ToneBlocker {
    /// A Dirac Live filter is selected.
    DiracFilter,
}

impl ToneBlocker {
    /// The reason as text, for example `a Dirac filter is selected`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DiracFilter => "a Dirac filter is selected",
        }
    }
}

impl std::fmt::Display for ToneBlocker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The settings rule that [`Error::InvalidConfig`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ConfigRule {
    /// `TelnetConfig`: a time that must be above 0 is 0.
    TelnetZeroTime,
    /// `TelnetConfig`: `reconnect_min` is above `reconnect_max`.
    TelnetReconnectMinAboveMax,
    /// `TelnetConfig`: `power_on_hold` is above `keep_alive`.
    TelnetPowerOnHoldAboveKeepAlive,
    /// `TelnetConfig`: `signal_wait_min` is above `signal_wait_max`.
    TelnetSignalWaitMinAboveMax,
    /// `TelnetConfig`: `signal_check` is not above `answer_quiet`.
    TelnetSignalCheckNotAboveAnswerQuiet,
    /// `HttpConfig`: `connect_timeout`, `request_timeout` or
    /// `max_response_bytes` is 0.
    HttpZeroValue,
    /// `Adaptive` pacing: a rate or `k` is not above 0.
    AdaptiveRatesOrKNotAboveZero,
    /// `Adaptive` pacing: `min_rate` is above `max_rate`.
    AdaptiveMinRateAboveMax,
    /// `Adaptive` pacing: `initial_rate` is below `min_rate` or above
    /// `max_rate`.
    AdaptiveInitialRateOutOfRange,
    /// `Adaptive` pacing: `alpha` is not above 0, or is above 1.
    AdaptiveAlphaOutOfRange,
    /// `Adaptive` pacing: `threshold` or `adjust_interval` is not above 0.
    AdaptiveThresholdOrIntervalNotAboveZero,
    /// `FollowUpRead`: a time that must be above 0 is 0.
    FollowUpZeroTime,
    /// `identify_on`, `AvrBuilder::probes` and `Probes::List`: the list of
    /// types and ports is empty.
    NoProbes,
    /// `AvrBuilder::web_interface_port`: the port uses HTTPS, but the
    /// `https` feature is off. `AvrBuilder::web_interface_probe_ports`: all
    /// ports use HTTPS, but the feature is off.
    HttpsFeatureOff,
    /// `AvrBuilder::web_interface_probe_ports`: the list of ports is empty.
    NoWebInterfacePorts,
    /// A rule of the HEOS settings.
    #[cfg(feature = "heos")]
    Heos(denon_marantz_heos::ConfigRule),
    /// `HeosRetry`: the list of waits is empty.
    #[cfg(feature = "heos")]
    HeosRetryNoWaits,
    /// `HeosRetry`: a wait or `fast_interval` is 0.
    #[cfg(feature = "heos")]
    HeosRetryZeroTime,
}

impl ConfigRule {
    /// The rule as text, for example `min_rate must not be above max_rate`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TelnetZeroTime => {
                "connect_timeout, write_timeout, keep_alive, reconnect_min and answer_quiet must be above 0"
            }
            Self::TelnetReconnectMinAboveMax => "reconnect_min must not be above reconnect_max",
            Self::TelnetPowerOnHoldAboveKeepAlive => "power_on_hold must not be above keep_alive",
            Self::TelnetSignalWaitMinAboveMax => {
                "signal_wait_min must not be above signal_wait_max"
            }
            Self::TelnetSignalCheckNotAboveAnswerQuiet => "signal_check must be above answer_quiet",
            Self::HttpZeroValue => {
                "connect_timeout, request_timeout and max_response_bytes must be above 0"
            }
            Self::AdaptiveRatesOrKNotAboveZero => "rates and k must be above 0",
            Self::AdaptiveMinRateAboveMax => "min_rate must not be above max_rate",
            Self::AdaptiveInitialRateOutOfRange => "initial_rate must be from min_rate to max_rate",
            Self::AdaptiveAlphaOutOfRange => "alpha must be above 0 and up to 1",
            Self::AdaptiveThresholdOrIntervalNotAboveZero => {
                "threshold and adjust_interval must be above 0"
            }
            Self::FollowUpZeroTime => "quiet, longest_wait and retry_every must be above 0",
            Self::NoProbes => "the list of types and ports to try must not be empty",
            Self::HttpsFeatureOff => {
                "web interface port 443 and ports that end in 443 use HTTPS, which needs the https feature"
            }
            Self::NoWebInterfacePorts => "the list of web interface ports must not be empty",
            #[cfg(feature = "heos")]
            Self::Heos(rule) => rule.as_str(),
            #[cfg(feature = "heos")]
            Self::HeosRetryNoWaits => "the list of HEOS retry waits must not be empty",
            #[cfg(feature = "heos")]
            Self::HeosRetryZeroTime => "HEOS retry waits and fast_interval must be above 0",
        }
    }
}

impl std::fmt::Display for ConfigRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error of the client.
///
/// Errors from requests say which request failed. Use the `is_*` methods to
/// react without matching each variant.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The receiver did not answer in time.
    #[error("{request}: no answer within {limit:?}")]
    Timeout {
        /// The request, for example `GET http://192.0.2.5:80/goform/Deviceinfo.xml`.
        request: String,
        /// The time that was allowed.
        limit: Duration,
        /// The request may have reached the receiver. `false` if it surely
        /// did not: the connection could not be opened. See
        /// [`Error::is_not_sent`].
        sent: bool,
    },
    /// The connection failed, or it was closed before the answer.
    #[error("{request}: network error: {}", Chain(&**source))]
    Network {
        /// The request.
        request: String,
        /// Cause.
        #[source]
        source: Source,
        /// The request may have reached the receiver. `false` if it surely
        /// did not: the connection could not be opened. See
        /// [`Error::is_not_sent`].
        sent: bool,
    },
    /// The receiver answered with an HTTP status that is not a success.
    #[error("{request}: the receiver answered with HTTP status {status}")]
    Status {
        /// The request.
        request: String,
        /// HTTP status code.
        status: u16,
    },
    /// The receiver refused the request with HTTP status 403.
    #[error("{request}: the receiver refused the request (HTTP 403)")]
    Forbidden {
        /// The request.
        request: String,
    },
    /// The answer is not valid HTTP, or a TLS error came before the answer,
    /// for example a failed handshake.
    #[error("{request}: invalid answer: {}", Chain(&**source))]
    InvalidResponse {
        /// The request.
        request: String,
        /// Cause.
        #[source]
        source: Source,
    },
    /// The answer is not what the protocol allows, for example HTML or bad XML.
    #[error("{request}: {source}")]
    Protocol {
        /// The request.
        request: String,
        /// Cause.
        #[source]
        source: denon_marantz_proto::Error,
    },
    /// The answer is larger than the limit.
    #[error("{request}: the answer is larger than {limit} bytes")]
    ResponseTooLarge {
        /// The request.
        request: String,
        /// The limit in bytes.
        limit: usize,
    },
    /// The receiver answered, but nothing was read: every page that was asked
    /// for was missing, refused, not readable or had no values.
    #[error("nothing was read: no page that was asked for could be read")]
    NothingRead,
    /// The library does not know the code of this sound mode of the list or
    /// of this group, so nothing was sent. Select it with the code, see
    /// `ZoneControl::select_sound_mode`. All Zone Stereo has no sound mode
    /// code: use `Command::AllZoneStereo`.
    #[error("the library has no code for the sound mode {0}")]
    UnknownSoundMode(String),
    /// The task of a start was stopped before it was finished, by
    /// `Started::stop` or by the runtime. It is only in the report or the
    /// check of the known values of that start.
    #[error("the start was stopped before it finished")]
    Stopped,
    /// Another start of this receiver is still running, so nothing was read.
    /// A start is running until its report is there, or until its task has
    /// ended after a stop.
    #[error("another start of this receiver is still running")]
    StartRunning,
    /// The command asks for a value (its line ends with `?`), and the
    /// receiver answers that on telnet only, so nothing was sent over HTTP.
    /// Another try over HTTP gives the same error.
    #[error("the command asks for a value, which the receiver answers on telnet only")]
    QueryNeedsTelnet,
    /// The telnet connection is not open, so nothing was sent. A line whose
    /// write was begun gives [`Error::Network`] instead.
    #[error("the telnet connection is not open")]
    NotConnected,
    /// Too many telnet lines wait to be sent. Nothing was sent.
    #[error("too many telnet lines wait to be sent")]
    QueueFull,
    /// A command cannot be sent, for example because its text has a control
    /// character.
    #[error("invalid command: {0}")]
    InvalidCommand(#[source] denon_marantz_proto::Error),
    /// A value for a command is not valid: a number outside the range that
    /// the receiver accepts or between its steps, or a volume with a half dB
    /// step where the receiver takes whole dB. Nothing was sent.
    #[error("{what} is out of range")]
    NumberOutOfRange {
        /// The value, see [`Argument`](crate::Argument).
        what: denon_marantz_proto::Argument,
    },
    /// The receiver or the zone does not have this: a remote key of another
    /// brand, or a setting that only zone 2 and zone 3 have. Nothing was sent.
    #[error("not supported: {0}")]
    Unsupported(#[source] denon_marantz_proto::Error),
    /// A request is not valid: the host or the path.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    /// The receiver does not have the zone.
    #[error("the receiver has no {}", .0.name())]
    NoSuchZone(Zone),
    /// The zone has no sound mode. Only the main zone has one.
    #[error("{} has no sound mode", .0.name())]
    NoSoundMode(Zone),
    /// The volume is not from -80 to +18 dB, or not a number.
    #[error("volume {0} dB is not from -80 to 18 dB")]
    VolumeOutOfRange(f32),
    /// The bass or treble level is not from -6 to +6 dB.
    #[error("tone level {0} dB is not from -6 to 6 dB")]
    ToneOutOfRange(i8),
    /// The containment amount is not from 1 to 7.
    #[error("containment amount {0} is not from 1 to 7")]
    ContainmentOutOfRange(u8),
    /// Tone control would not turn on. The receiver ignores the command and
    /// sends no error. Nothing was sent.
    #[error("tone control cannot be turned on: {0}")]
    ToneControlBlocked(ToneBlocker),
    /// An Audyssey setting cannot be used while a Dirac Live filter is
    /// selected: Dirac and Audyssey do not work together, and the receiver
    /// ignores the setting. Nothing was sent. Turn the Dirac filter off, or
    /// select an Audyssey MultEQ mode, first.
    #[error("Audyssey settings are ignored while a Dirac filter is selected")]
    AudysseyBlockedByDirac,
    /// The reference level offset works only with Dynamic EQ on. Nothing was
    /// sent.
    #[error("the reference level offset needs Dynamic EQ to be on")]
    DynamicEqOff,
    /// The Auro settings work only in the Auro-3D and Auro 2D Surround sound
    /// modes. The receiver ignores them in other modes. Nothing was sent.
    /// Select an Auro sound mode first.
    #[error("Auro settings are ignored outside the Auro sound modes")]
    AuroBlockedBySoundMode,
    /// The main zone is not on, as far as the state knows. Nothing was sent.
    /// See [`Avr::telnet_probe`](crate::Avr::telnet_probe).
    #[error("the main zone is not on")]
    MainZoneOff,
    /// The Dirac Live slot is not 1, 2 or 3.
    #[error("Dirac slot {0} is not 1, 2 or 3")]
    DiracSlotOutOfRange(u8),
    /// No Dirac Live slot has this name, as far as the state knows.
    #[error("no Dirac slot is named {0:?}")]
    UnknownDiracSlot(String),
    /// The receiver does not support Dirac Live.
    #[error("the receiver does not support Dirac Live")]
    DiracNotSupported,
    /// The state does not know the value of the setting, so the toggle does
    /// not know the other value. Nothing was sent. See
    /// [`Avr::toggle`](crate::Avr::toggle).
    #[error("the value of {0:?} is not known yet")]
    ToggleStateUnknown(Toggle),
    /// The form of the tuner presets is not known: the receiver has not
    /// reported a preset (of HD Radio for the HD calls), no form was given,
    /// and the receiver is not
    /// [`SpecGeneration::Current`](crate::SpecGeneration::Current). Nothing
    /// was sent. See
    /// [`TunerControl::select_preset`](crate::TunerControl::select_preset).
    #[error("the form of the tuner presets is not known")]
    PresetFormUnknown,
    /// A setting is not valid.
    #[error("invalid setting: {0}")]
    InvalidConfig(ConfigRule),
    /// The key for a factory reset is not the last one from `reset_key`, it
    /// was used, or it is older than 60 seconds.
    #[error("the reset key is not valid")]
    ResetKeyInvalid,
    /// The HEOS connection failed.
    #[cfg(feature = "heos")]
    #[error("HEOS: {0}")]
    Heos(#[source] denon_marantz_heos::Error),
    /// The receiver has no HEOS, see [`Info::has_heos`](crate::Info::has_heos).
    #[cfg(feature = "heos")]
    #[error("the receiver has no HEOS")]
    HeosNotSupported,
}

/// Used in place of the HEOS error type when the `heos` feature is off. It
/// has no values.
#[cfg(not(feature = "heos"))]
struct Never(std::convert::Infallible);

#[cfg(not(feature = "heos"))]
macro_rules! never_checks {
    ($($name:ident),*) => {
        impl Never {
            $(const fn $name(&self) -> bool {
                match self.0 {}
            })*
        }
    };
}

// Each HEOS check that `Error` calls through `heos()` needs a name here.
#[cfg(not(feature = "heos"))]
never_checks!(
    is_invalid_config,
    is_invalid_input,
    is_state_unknown,
    is_not_possible,
    is_transient,
    is_timeout,
    is_network,
    is_not_sent,
    is_rejected,
    is_invalid_response
);

impl Error {
    /// The request that failed, if the error comes from a request. For HEOS,
    /// it is the connect step or the command, for example `player/play_next`.
    #[must_use]
    pub fn request(&self) -> Option<&str> {
        match self {
            Self::Timeout { request, .. }
            | Self::Network { request, .. }
            | Self::Status { request, .. }
            | Self::Forbidden { request }
            | Self::InvalidResponse { request, .. }
            | Self::Protocol { request, .. }
            | Self::ResponseTooLarge { request, .. } => Some(request),
            Self::Stopped
            | Self::StartRunning
            | Self::QueryNeedsTelnet
            | Self::NothingRead
            | Self::NotConnected
            | Self::QueueFull
            | Self::InvalidCommand(_)
            | Self::NumberOutOfRange { .. }
            | Self::Unsupported(_)
            | Self::InvalidRequest(_)
            | Self::NoSuchZone(_)
            | Self::NoSoundMode(_)
            | Self::VolumeOutOfRange(_)
            | Self::ToneOutOfRange(_)
            | Self::ContainmentOutOfRange(_)
            | Self::ToneControlBlocked(_)
            | Self::DynamicEqOff
            | Self::AudysseyBlockedByDirac
            | Self::AuroBlockedBySoundMode
            | Self::MainZoneOff
            | Self::DiracSlotOutOfRange(_)
            | Self::UnknownDiracSlot(_)
            | Self::UnknownSoundMode(_)
            | Self::DiracNotSupported
            | Self::PresetFormUnknown
            | Self::ToggleStateUnknown(_)
            | Self::InvalidConfig(_)
            | Self::ResetKeyInvalid => None,
            #[cfg(feature = "heos")]
            Self::Heos(
                denon_marantz_heos::Error::Timeout { request, .. }
                | denon_marantz_heos::Error::Network { request, .. },
            ) => Some(request),
            #[cfg(feature = "heos")]
            Self::Heos(
                denon_marantz_heos::Error::Disconnected { command }
                | denon_marantz_heos::Error::Failed { command, .. }
                | denon_marantz_heos::Error::Protocol { command, .. }
                | denon_marantz_heos::Error::NotPossible { command }
                | denon_marantz_heos::Error::StateUnknown { command },
            ) => Some(command),
            #[cfg(feature = "heos")]
            Self::Heos(_) | Self::HeosNotSupported => None,
        }
    }

    /// The HEOS error inside, if this is [`Error::Heos`].
    #[cfg(feature = "heos")]
    const fn heos(&self) -> Option<&denon_marantz_heos::Error> {
        match self {
            Self::Heos(error) => Some(error),
            _ => None,
        }
    }

    #[cfg(not(feature = "heos"))]
    const fn heos(&self) -> Option<&Never> {
        let _ = self;
        None
    }

    /// Returns true if nothing was sent because the telnet connection is not
    /// open.
    #[must_use]
    pub const fn is_not_connected(&self) -> bool {
        matches!(self, Self::NotConnected)
    }

    /// Returns true if the caller gave a value that cannot be sent: text with
    /// a control character, a number out of range, an unknown name or a bad
    /// request, also for HEOS. Nothing was sent.
    #[must_use]
    pub const fn is_invalid_input(&self) -> bool {
        matches!(self.heos(), Some(error) if error.is_invalid_input())
            || matches!(
                self,
                Self::InvalidCommand(_)
                    | Self::InvalidRequest(_)
                    | Self::NumberOutOfRange { .. }
                    | Self::VolumeOutOfRange(_)
                    | Self::ToneOutOfRange(_)
                    | Self::ContainmentOutOfRange(_)
                    | Self::DiracSlotOutOfRange(_)
                    | Self::UnknownDiracSlot(_)
                    | Self::UnknownSoundMode(_)
                    | Self::ResetKeyInvalid
            )
    }

    /// Returns true if the receiver is in a state that does not allow the
    /// call: tone control, Audyssey, the reference level offset or the Auro
    /// settings, or the telnet probe while the main zone is off. Nothing was
    /// sent. The error names the reason. Change the other setting, or turn
    /// on the main zone, first.
    #[must_use]
    pub const fn is_blocked(&self) -> bool {
        matches!(
            self,
            Self::ToneControlBlocked(_)
                | Self::AudysseyBlockedByDirac
                | Self::DynamicEqOff
                | Self::AuroBlockedBySoundMode
                | Self::MainZoneOff
        )
    }

    /// Returns true if the call needs a value that the state does not know
    /// yet: the value of a toggle, the form of the tuner presets, or a HEOS
    /// play mode. Nothing was sent. Try again after the receiver reports it,
    /// or give the form to the tuner preset calls.
    #[must_use]
    pub const fn is_state_unknown(&self) -> bool {
        matches!(self.heos(), Some(error) if error.is_state_unknown())
            || matches!(self, Self::ToggleStateUnknown(_) | Self::PresetFormUnknown)
    }

    /// Returns true if the HEOS item that plays does not allow the command,
    /// for example a pause of a station. Nothing was sent.
    #[must_use]
    pub const fn is_not_possible(&self) -> bool {
        matches!(self.heos(), Some(error) if error.is_not_possible())
    }

    /// Returns true if this receiver or zone does not have the function:
    /// Dirac Live, HEOS, a zone, the sound mode of a zone or a remote key, or if the
    /// way does not allow it: a query over HTTP. Another try gives the same
    /// error. Nothing was sent.
    #[must_use]
    pub const fn is_unsupported(&self) -> bool {
        #[cfg(feature = "heos")]
        if matches!(self, Self::HeosNotSupported) {
            return true;
        }
        matches!(
            self,
            Self::Unsupported(_)
                | Self::NoSuchZone(_)
                | Self::NoSoundMode(_)
                | Self::DiracNotSupported
                | Self::QueryNeedsTelnet
        )
    }

    /// Returns true if a setting is not valid. For HEOS, see
    /// [`heos::Error::is_invalid_config`](denon_marantz_heos::Error::is_invalid_config).
    #[must_use]
    pub const fn is_invalid_config(&self) -> bool {
        matches!(self.heos(), Some(error) if error.is_invalid_config())
            || matches!(self, Self::InvalidConfig(_))
    }

    /// Returns true if another try can work: the receiver could not be
    /// reached, the telnet connection is not open now and the task opens it
    /// again, or too many lines wait. For HEOS, also a command that failed
    /// because the device is busy, see
    /// [`heos::Error::is_transient`](denon_marantz_heos::Error::is_transient).
    #[must_use]
    pub const fn is_transient(&self) -> bool {
        self.is_unreachable()
            || matches!(self, Self::NotConnected | Self::QueueFull)
            || matches!(self.heos(), Some(error) if error.is_transient())
    }

    /// Returns true if the receiver did not answer in time, also on HEOS.
    #[must_use]
    pub const fn is_timeout(&self) -> bool {
        matches!(self, Self::Timeout { .. })
            || matches!(self.heos(), Some(error) if error.is_timeout())
    }

    /// Returns true if the receiver could not be reached: it did not answer in
    /// time or the connection failed, also on HEOS. Another try can work.
    #[must_use]
    pub const fn is_unreachable(&self) -> bool {
        self.is_timeout() || self.is_network()
    }

    /// Returns true if the connection failed, also on HEOS. Another try can
    /// work.
    #[must_use]
    pub const fn is_network(&self) -> bool {
        matches!(self, Self::Network { .. })
            || matches!(self.heos(), Some(error) if error.is_network())
    }

    /// Returns true if the request surely did not reach the receiver: the
    /// connection could not be opened, telnet is not open, or too many lines
    /// wait. Sending it again cannot run a command twice. A reset, a closed
    /// connection or a timeout after the connection was open gives false. It
    /// is only for errors of the connection: others, for example invalid
    /// input, give false. A TLS error gives false. For HEOS, see
    /// [`heos::Error::is_not_sent`](denon_marantz_heos::Error::is_not_sent).
    #[must_use]
    pub const fn is_not_sent(&self) -> bool {
        matches!(
            self,
            Self::Timeout { sent: false, .. }
                | Self::Network { sent: false, .. }
                | Self::NotConnected
                | Self::QueueFull
        ) || matches!(self.heos(), Some(error) if error.is_not_sent())
    }

    /// Returns true if the receiver answered that it did not do the request:
    /// an HTTP error status, or a HEOS command that failed, also if it failed
    /// because the device is busy, see
    /// [`heos::Error::is_busy`](denon_marantz_heos::Error::is_busy).
    #[must_use]
    pub const fn is_rejected(&self) -> bool {
        self.is_status() || matches!(self.heos(), Some(error) if error.is_rejected())
    }

    /// Returns true if the receiver refused the connection: nothing listens
    /// on the port.
    #[cfg(feature = "http")]
    pub(crate) fn is_connection_refused(&self) -> bool {
        let Self::Network { source, .. } = self else {
            return false;
        };
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(&**source);
        while let Some(error) = cause {
            if error
                .downcast_ref::<std::io::Error>()
                .is_some_and(|io| io.kind() == std::io::ErrorKind::ConnectionRefused)
            {
                return true;
            }
            cause = error.source();
        }
        false
    }

    /// Returns true if the receiver answered with an HTTP error status.
    #[must_use]
    pub const fn is_status(&self) -> bool {
        matches!(self, Self::Status { .. } | Self::Forbidden { .. })
    }

    /// Returns true if the receiver refused the request (HTTP 403).
    #[must_use]
    pub const fn is_forbidden(&self) -> bool {
        matches!(self, Self::Forbidden { .. })
    }

    /// Returns true if the receiver answered, but not in a way that makes
    /// sense, a TLS error came before the answer, or nothing that was asked
    /// for could be read, also on HEOS.
    #[must_use]
    pub const fn is_invalid_response(&self) -> bool {
        matches!(self.heos(), Some(error) if error.is_invalid_response())
            || matches!(
                self,
                Self::InvalidResponse { .. }
                    | Self::Protocol { .. }
                    | Self::ResponseTooLarge { .. }
                    | Self::NothingRead
            )
    }

    /// The error for a command that the library refused to build.
    #[cfg(feature = "http")]
    pub(crate) fn from_command(source: denon_marantz_proto::Error) -> Self {
        use denon_marantz_proto::Error as Proto;
        match source {
            Proto::ValueOutOfRange { what } => Self::NumberOutOfRange { what },
            Proto::UnsupportedKey | Proto::UnsupportedZone => Self::Unsupported(source),
            _ => Self::InvalidCommand(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use denon_marantz_proto::Argument;

    use super::*;

    /// An error with a cause, like the ones of the HTTP client.
    #[derive(Debug, thiserror::Error)]
    #[error("{text}")]
    struct Outer {
        text: &'static str,
        #[source]
        cause: std::io::Error,
    }

    #[test]
    fn network_errors_show_their_causes() {
        let refused = std::io::Error::from(std::io::ErrorKind::ConnectionRefused);
        let refused_text = refused.to_string();
        let error = Error::Network {
            request: "GET http://10.0.0.5/x".to_owned(),
            source: Box::new(Outer {
                text: "client error (Connect)",
                cause: refused,
            }),
            sent: false,
        };
        assert_eq!(
            error.to_string(),
            format!("GET http://10.0.0.5/x: network error: client error (Connect): {refused_text}")
        );
    }

    #[cfg(feature = "http")]
    #[test]
    fn a_refused_connection_is_found_in_the_causes() {
        let error = |kind| Error::Network {
            request: "GET http://10.0.0.5/x".to_owned(),
            source: Box::new(Outer {
                text: "client error (Connect)",
                cause: std::io::Error::from(kind),
            }),
            sent: false,
        };
        assert!(error(std::io::ErrorKind::ConnectionRefused).is_connection_refused());
        assert!(!error(std::io::ErrorKind::NetworkUnreachable).is_connection_refused());
        assert!(!Error::NotConnected.is_connection_refused());
    }

    #[cfg(feature = "http")]
    #[tokio::test]
    async fn a_closed_port_is_a_refused_connection() {
        // Port 1 is outside the ephemeral range, so no test server gets it.
        let port = 1;
        // Windows tries a refused connect again for about 2s before it fails.
        let config = crate::HttpConfig {
            connect_timeout: Duration::from_secs(10),
            ..crate::HttpConfig::default()
        };
        let client = crate::HttpClient::new("127.0.0.1", port, config).unwrap();
        let error = client.get("/").await.unwrap_err();
        assert!(error.is_connection_refused(), "{error}");
    }

    #[test]
    fn a_cause_with_the_same_text_is_left_out() {
        let error = Error::InvalidResponse {
            request: "GET http://10.0.0.5/x".to_owned(),
            source: Box::new(Outer {
                text: "closed",
                cause: std::io::Error::other("closed"),
            }),
        };
        assert_eq!(
            error.to_string(),
            "GET http://10.0.0.5/x: invalid answer: closed"
        );
    }

    #[test]
    fn requests_are_named_only_by_errors_of_a_request() {
        let status = Error::Status {
            request: "GET http://10.0.0.5/x".to_owned(),
            status: 500,
        };
        assert_eq!(status.request(), Some("GET http://10.0.0.5/x"));
        assert!(status.is_status());
        assert!(!status.is_unreachable());
        let timeout = Error::Timeout {
            request: "GET http://10.0.0.5/y".to_owned(),
            limit: Duration::from_secs(1),
            sent: true,
        };
        assert_eq!(timeout.request(), Some("GET http://10.0.0.5/y"));
        assert!(timeout.is_timeout() && timeout.is_unreachable());
        for error in [
            Error::NotConnected,
            Error::Stopped,
            Error::StartRunning,
            Error::QueryNeedsTelnet,
            Error::DiracNotSupported,
        ] {
            assert_eq!(error.request(), None, "{error}");
        }
        assert!(Error::NotConnected.is_not_connected());
        assert!(!Error::QueryNeedsTelnet.is_not_connected());
        assert!(Error::QueryNeedsTelnet.is_unsupported());
        assert!(!Error::QueryNeedsTelnet.is_transient());
    }

    #[test]
    fn typed_names_give_the_texts() {
        assert_eq!(
            Error::NumberOutOfRange {
                what: Argument::DelayTime
            }
            .to_string(),
            "delay time is out of range"
        );
        assert_eq!(
            Error::InvalidConfig(ConfigRule::TelnetSignalCheckNotAboveAnswerQuiet).to_string(),
            "invalid setting: signal_check must be above answer_quiet"
        );
        assert_eq!(
            ConfigRule::AdaptiveAlphaOutOfRange.to_string(),
            "alpha must be above 0 and up to 1"
        );
        #[cfg(feature = "heos")]
        assert_eq!(
            ConfigRule::Heos(denon_marantz_heos::ConfigRule::ReconnectMinAboveMax).to_string(),
            "reconnect_min must not be above reconnect_max"
        );
        #[cfg(feature = "heos")]
        assert_eq!(
            ConfigRule::HeosRetryZeroTime.to_string(),
            "HEOS retry waits and fast_interval must be above 0"
        );
        #[cfg(feature = "heos")]
        assert_eq!(
            ConfigRule::HeosRetryNoWaits.to_string(),
            "the list of HEOS retry waits must not be empty"
        );
    }

    #[test]
    fn input_errors_are_told_apart() {
        for error in [
            Error::DiracSlotOutOfRange(4),
            Error::UnknownDiracSlot("x".to_owned()),
            Error::NumberOutOfRange {
                what: Argument::QuickSelect,
            },
        ] {
            assert!(error.is_invalid_input(), "{error}");
            assert!(!error.is_blocked() && !error.is_unsupported(), "{error}");
        }
        let blocked = Error::ToneControlBlocked(ToneBlocker::DiracFilter);
        assert!(blocked.is_blocked() && !blocked.is_invalid_input());
        assert!(Error::AudysseyBlockedByDirac.is_blocked());
        assert!(Error::DynamicEqOff.is_blocked());
        assert!(Error::AuroBlockedBySoundMode.is_blocked());
        assert!(Error::MainZoneOff.is_blocked());
        assert!(Error::PresetFormUnknown.is_state_unknown());
        assert!(Error::ToggleStateUnknown(Toggle::GraphicEq).is_state_unknown());
        assert!(
            !Error::PresetFormUnknown.is_blocked() && !Error::PresetFormUnknown.is_not_possible()
        );
        for error in [
            Error::DiracNotSupported,
            Error::NoSoundMode(Zone::Zone2),
            Error::NoSuchZone(Zone::Zone3),
        ] {
            assert!(
                error.is_unsupported() && !error.is_invalid_input(),
                "{error}"
            );
        }
        assert!(Error::InvalidConfig(ConfigRule::FollowUpZeroTime).is_invalid_config());
        assert_eq!(
            Error::InvalidConfig(ConfigRule::NoProbes).to_string(),
            "invalid setting: the list of types and ports to try must not be empty"
        );
        assert!(!Error::InvalidConfig(ConfigRule::FollowUpZeroTime).is_invalid_input());
        assert_eq!(
            ToneBlocker::DiracFilter.to_string(),
            "a Dirac filter is selected"
        );
        assert!(!Error::Stopped.is_invalid_input());
    }

    #[cfg(feature = "http")]
    #[test]
    fn a_command_error_has_the_variant_of_its_reason() {
        use denon_marantz_proto::Error as Proto;
        assert!(matches!(
            Error::from_command(Proto::ValueOutOfRange {
                what: Argument::Balance
            }),
            Error::NumberOutOfRange {
                what: Argument::Balance
            }
        ));
        assert!(Error::from_command(Proto::UnsupportedKey).is_unsupported());
        assert!(Error::from_command(Proto::UnsupportedZone).is_unsupported());
        let text = Error::from_command(Proto::InvalidCommandText);
        assert!(matches!(text, Error::InvalidCommand(_)) && text.is_invalid_input());
    }

    #[test]
    fn only_errors_before_the_connection_are_not_sent() {
        let timeout = |sent| Error::Timeout {
            request: "x".to_owned(),
            limit: Duration::from_secs(1),
            sent,
        };
        assert!(timeout(false).is_not_sent());
        assert!(!timeout(true).is_not_sent());
        assert!(Error::NotConnected.is_not_sent());
        assert!(!Error::NothingRead.is_not_sent());
    }

    #[test]
    fn transient_errors_can_work_on_another_try() {
        assert!(Error::NotConnected.is_transient());
        let timeout = Error::Timeout {
            request: "x".to_owned(),
            limit: Duration::from_secs(1),
            sent: true,
        };
        assert!(timeout.is_transient());
        assert!(!Error::DiracNotSupported.is_transient());
        assert!(Error::NothingRead.is_invalid_response());
    }

    #[test]
    fn a_full_queue_is_not_sent_and_transient() {
        let error = Error::QueueFull;
        assert!(error.is_not_sent() && error.is_transient());
        assert!(!error.is_not_connected() && !error.is_network() && !error.is_timeout());
        assert!(!error.is_rejected() && !error.is_invalid_input());
        assert_eq!(error.request(), None);
    }

    #[test]
    fn only_a_status_is_rejected() {
        let status = Error::Status {
            request: "GET http://10.0.0.5/x".to_owned(),
            status: 403,
        };
        assert!(status.is_rejected());
        assert!(!Error::NotConnected.is_rejected());
        assert!(!Error::NothingRead.is_rejected());
    }

    #[cfg(feature = "heos")]
    #[test]
    fn checks_look_into_heos_errors() {
        use denon_marantz_heos::Error as HeosError;
        use denon_marantz_heos::proto::{Error as HeosProto, ErrorCode, Failure};
        let timeout = |sent| HeosError::Timeout {
            request: "connect".to_owned(),
            limit: Duration::from_secs(1),
            sent,
        };
        let inners = [
            timeout(false),
            timeout(true),
            HeosError::Network {
                request: "connect".to_owned(),
                source: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
            },
            HeosError::NotConnected,
            HeosError::Disconnected {
                command: "player/play_next",
            },
            HeosError::QueueFull,
            HeosError::Failed {
                command: "player/play_next",
                failure: Failure {
                    code: None,
                    text: "".into(),
                    system_code: None,
                },
            },
            HeosError::Failed {
                command: "player/play_next",
                failure: Failure {
                    code: Some(ErrorCode::ProcessingPreviousCommand),
                    text: "".into(),
                    system_code: None,
                },
            },
            HeosError::Protocol {
                command: "player/get_players",
                source: HeosProto::NoPayload,
            },
            HeosError::InvalidCommand(HeosProto::ValueOutOfRange {
                what: denon_marantz_heos::proto::Argument::Preset,
            }),
            HeosError::NotPossible {
                command: "player/play_next",
            },
            HeosError::StateUnknown {
                command: "player/set_play_mode",
            },
            HeosError::InvalidConfig(denon_marantz_heos::ConfigRule::ZeroTime),
        ];
        let requests = [
            Some("connect"),
            Some("connect"),
            Some("connect"),
            None,
            Some("player/play_next"),
            None,
            Some("player/play_next"),
            Some("player/play_next"),
            Some("player/get_players"),
            None,
            Some("player/play_next"),
            Some("player/set_play_mode"),
            None,
        ];
        // The HEOS crate tests the values; here each check must pass them on.
        for (inner, request) in inners.into_iter().zip(requests) {
            let expected = [
                inner.is_not_sent(),
                inner.is_timeout(),
                inner.is_network(),
                inner.is_transient(),
                inner.is_rejected(),
                inner.is_invalid_response(),
                inner.is_invalid_input(),
                inner.is_state_unknown(),
                inner.is_not_possible(),
                inner.is_invalid_config(),
            ];
            let error = Error::Heos(inner);
            assert_eq!(error.request(), request, "{error}");
            let found = [
                error.is_not_sent(),
                error.is_timeout(),
                error.is_network(),
                error.is_transient(),
                error.is_rejected(),
                error.is_invalid_response(),
                error.is_invalid_input(),
                error.is_state_unknown(),
                error.is_not_possible(),
                error.is_invalid_config(),
            ];
            assert_eq!(found, expected, "{error}");
            // The telnet checks stay false for HEOS errors.
            assert!(!error.is_not_connected() && !error.is_status(), "{error}");
        }
        assert!(!Error::HeosNotSupported.is_transient());
        assert!(Error::HeosNotSupported.is_unsupported());
    }
}
