//! Errors of this crate.

use core::fmt;

/// The value that [`Error::ValueOutOfRange`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Argument {
    /// The volume of a zone.
    Volume,
    /// The volume limit of a zone.
    VolumeLimit,
    /// The volume of a zone when it turns on.
    PowerOnVolume,
    /// The fixed volume of a zone.
    FixedVolume,
    /// A channel level of zone 2 or zone 3 that is outside -12 to +12 dB.
    /// A value outside the range that the receiver lists gives
    /// [`Argument::LeftLevel`] or [`Argument::RightLevel`].
    ChannelLevel,
    /// The level of the left channel of zone 2 or zone 3.
    LeftLevel,
    /// The level of the right channel of zone 2 or zone 3.
    RightLevel,
    /// The bass level of zone 2 or zone 3.
    Bass,
    /// The treble level of zone 2 or zone 3.
    Treble,
    /// A bass or treble level of the main zone that is outside -6 to +6 dB.
    MainZoneTone,
    /// The number of a quick select.
    QuickSelect,
    /// The auto standby time of a zone.
    AutoStandby,
    /// The minutes of the sleep timer of a zone.
    SleepTimer,
    /// The number of a tuner preset.
    TunerPreset,
    /// A multicast channel of HD Radio.
    HdMulticastChannel,
    /// The number of a network audio preset.
    NetworkAudioPreset,
    /// The level of the Bluetooth transmitter.
    BluetoothLevel,
    /// The number of a favorite.
    Favorite,
    /// A digit of the remote.
    Digit,
    /// The code of a remote key.
    KeyCode,
    /// The picture contrast.
    Contrast,
    /// The picture brightness.
    Brightness,
    /// The picture saturation.
    Saturation,
    /// The picture enhancer.
    Enhancer,
    /// The containment amount of Audyssey.
    ContainmentAmount,
    /// The Auro-Matic strength.
    AuroMaticStrength,
    /// The IMAX high pass filter.
    ImaxHighPass,
    /// The IMAX low pass filter.
    ImaxLowPass,
    /// The number of a subwoofer.
    SubwooferNumber,
    /// The low pass filter of the tactile transducer.
    TactileLowPass,
    /// The LFE level of a 7.1 input.
    LfeExternalInput,
    /// The balance.
    Balance,
    /// The effect level.
    EffectLevel,
    /// The center image.
    CenterImage,
    /// The center gain.
    CenterGain,
    /// The LFE level.
    LfeLevel,
    /// The center width.
    CenterWidth,
    /// The dimension.
    Dimension,
    /// The bass sync.
    BassSync,
    /// The dialog control.
    DialogControl,
    /// The delay time.
    DelayTime,
    /// The audio delay.
    AudioDelay,
    /// The dialog level.
    DialogLevel,
    /// The stage width of Audyssey DSX.
    StageWidth,
    /// The stage height of Audyssey DSX.
    StageHeight,
}

impl Argument {
    /// The name in words, for example `delay time`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Volume => "volume",
            Self::VolumeLimit => "volume limit",
            Self::PowerOnVolume => "power on volume",
            Self::FixedVolume => "fixed volume",
            Self::ChannelLevel => "channel level",
            Self::LeftLevel => "left level",
            Self::RightLevel => "right level",
            Self::Bass => "bass",
            Self::Treble => "treble",
            Self::MainZoneTone => "main zone bass or treble",
            Self::QuickSelect => "quick select",
            Self::AutoStandby => "auto standby",
            Self::SleepTimer => "sleep timer",
            Self::TunerPreset => "tuner preset",
            Self::HdMulticastChannel => "HD Radio multicast channel",
            Self::NetworkAudioPreset => "network audio preset",
            Self::BluetoothLevel => "Bluetooth level",
            Self::Favorite => "favorite",
            Self::Digit => "digit",
            Self::KeyCode => "key code",
            Self::Contrast => "contrast",
            Self::Brightness => "brightness",
            Self::Saturation => "saturation",
            Self::Enhancer => "enhancer",
            Self::ContainmentAmount => "containment amount",
            Self::AuroMaticStrength => "Auro-Matic strength",
            Self::ImaxHighPass => "IMAX high pass filter",
            Self::ImaxLowPass => "IMAX low pass filter",
            Self::SubwooferNumber => "subwoofer number",
            Self::TactileLowPass => "tactile transducer low pass filter",
            Self::LfeExternalInput => "LFE level of a 7.1 input",
            Self::Balance => "balance",
            Self::EffectLevel => "effect level",
            Self::CenterImage => "center image",
            Self::CenterGain => "center gain",
            Self::LfeLevel => "LFE level",
            Self::CenterWidth => "center width",
            Self::Dimension => "dimension",
            Self::BassSync => "bass sync",
            Self::DialogControl => "dialog control",
            Self::DelayTime => "delay time",
            Self::AudioDelay => "audio delay",
            Self::DialogLevel => "dialog level",
            Self::StageWidth => "stage width",
            Self::StageHeight => "stage height",
        }
    }
}

impl fmt::Display for Argument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Error of this crate.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Text for a command is empty or has a control character: a carriage
    /// return would end the command and start a new one. Or the telnet
    /// command is longer than [`MAX_LINE_LEN`](crate::telnet::MAX_LINE_LEN).
    #[error("command text is empty, too long or contains a control character")]
    InvalidCommandText,
    /// The source has no known telnet name, so it cannot be selected on
    /// telnet, for example [`Source::AirPlay`](crate::Source::AirPlay). Or
    /// the telnet text of the source is `SOURCE`, as for
    /// [`Source::MainSource`](crate::Source::MainSource), and the zone is the
    /// main zone.
    #[error("the source cannot be selected over telnet in this zone")]
    NoTelnetSource,
    /// A value for a command is not valid: a number outside the range that
    /// the receiver accepts or between its steps, or a volume with a half dB
    /// step where the receiver takes whole dB.
    #[error("{what} is out of range")]
    ValueOutOfRange {
        /// The value.
        what: Argument,
    },
    /// The brand or the zone of the receiver has no such remote key.
    #[error("the receiver has no such remote key")]
    UnsupportedKey,
    /// The zone does not have the setting.
    #[error("the setting is not available for this zone")]
    UnsupportedZone,
    /// A device description is not from a supported receiver.
    #[error("the device description is not from a Denon or Marantz receiver")]
    UnsupportedDevice,
    /// The name of an XML element is not valid.
    #[error("XML element name is not valid")]
    InvalidName,
    /// The commands of one `AppCommand` request are not all for the same
    /// endpoint.
    #[error("the commands of the request have different endpoints")]
    MixedEndpoints,
    /// A document is not valid XML or has a DTD.
    #[error("invalid XML ({what}) at byte {position}, document starts with {start}")]
    InvalidXml {
        /// What is wrong.
        what: &'static str,
        /// Byte position of the problem.
        position: usize,
        /// First bytes of the document as hex.
        start: String,
    },
    /// The receiver returned an HTML page instead of XML.
    #[error("response is an HTML page")]
    HtmlResponse,
    /// The response has a different number of items than the request.
    #[error("response has {actual} items, request has {expected}")]
    UnexpectedItemCount {
        /// Number of commands in the request.
        expected: usize,
        /// Number of items in the response.
        actual: usize,
    },
    /// A page of the web interface is well-formed XML, but it is not the page
    /// that was asked for.
    #[error("the page is not the expected one: {expected}")]
    UnexpectedDocument {
        /// What the page should have.
        expected: &'static str,
    },
    /// The response has an element other than `cmd` or `error`.
    #[error("response has an unexpected element at item {index}")]
    UnexpectedElement {
        /// Index of the item.
        index: usize,
    },
}

impl Error {
    /// Returns true if the error comes from a value that the caller gave:
    /// text, a number, a source, a key, a zone or a list of commands.
    #[must_use]
    pub const fn is_invalid_input(&self) -> bool {
        matches!(
            self,
            Self::InvalidCommandText
                | Self::NoTelnetSource
                | Self::InvalidName
                | Self::MixedEndpoints
                | Self::ValueOutOfRange { .. }
                | Self::UnsupportedKey
                | Self::UnsupportedZone
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_the_value() {
        assert_eq!(Argument::Volume.to_string(), "volume");
        assert_eq!(
            Argument::LfeExternalInput.to_string(),
            "LFE level of a 7.1 input"
        );
        assert_eq!(
            Error::ValueOutOfRange {
                what: Argument::HdMulticastChannel
            }
            .to_string(),
            "HD Radio multicast channel is out of range"
        );
    }
}
