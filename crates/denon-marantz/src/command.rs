//! Commands as text, for telnet and for HTTP.

use std::fmt::Write as _;

use denon_marantz_proto::telnet::Command;
use denon_marantz_proto::{
    Brand, DeviceRanges, DeviceSettingValue, Setting, TunerCommand, VideoSettingValue, Zone,
    ZoneSettingValue,
};

use crate::error::Error;

/// The page that runs a command from the text of the query part.
const COMMAND_PATH: &str = "/goform/formiPhoneAppDirect.xml?";

/// Encodes a command for a zone of a receiver of this brand. The line ends
/// with the carriage return of the telnet protocol.
pub(crate) fn encode(brand: Brand, zone: Zone, command: &Command<'_>) -> Result<String, Error> {
    let mut line = String::with_capacity(32);
    command
        .write_line(brand, zone, &mut line)
        .map_err(Error::from_command)?;
    Ok(line)
}

/// As [`encode`], and refuses a value outside the ranges that the receiver
/// lists.
pub(crate) fn encode_checked(
    brand: Brand,
    ranges: &DeviceRanges,
    zone: Zone,
    command: &Command<'_>,
) -> Result<String, Error> {
    ranges.check(zone, command).map_err(Error::from_command)?;
    encode(brand, zone, command)
}

/// The path and query that run the line over HTTP.
pub(crate) fn http_path(line: &str) -> String {
    let text = line.trim_end();
    let mut path = String::with_capacity(COMMAND_PATH.len() + text.len() + 8);
    path.push_str(COMMAND_PATH);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b':') {
            path.push(char::from(byte));
        } else {
            let _ = write!(path, "%{byte:02X}");
        }
    }
    path
}

/// A set of [`Reads`], one bit for each.
pub(crate) type ReadBits = u16;

/// A [`ReadBits`] that several tasks change.
pub(crate) type AtomicReadBits = std::sync::atomic::AtomicU16;

/// What a command changes that the receiver reports over HTTP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    Power,
    Volume,
    Source,
    SoundMode,
    /// The sound mode after a source command of the main zone. It is read
    /// with the source and is not looked for by itself.
    SourceSoundMode,
    Device,
    /// Tone control, bass and treble of the main zone.
    Tone,
    /// The Audyssey settings.
    Audyssey,
    /// The band and the frequency of the tuner.
    Tuner,
    /// The HDMI output.
    HdmiOutput,
    /// The fast part of the settings of `AppCommand0300.xml`.
    Settings,
    /// The slow part of the settings of `AppCommand0300.xml`.
    SlowSettings,
}

impl Reads {
    /// The reads in [`Reads::after`] that show the values of the zone of the
    /// command only: such a read has nothing new if the HTTP reads do not
    /// have the zone.
    pub(crate) const fn of_one_zone(command: &Command<'_>) -> ReadBits {
        let bits = Self::Volume.bit() | Self::Source.bit();
        match command {
            // The power of the device is the power of all zones.
            Command::DevicePowerOn | Command::DevicePowerStandby => bits,
            Command::SetZoneSetting(ZoneSettingValue::AutoStandby(_)) => {
                bits | Self::Power.bit() | Self::Device.bit()
            }
            _ => bits | Self::Power.bit(),
        }
    }

    /// The values that an HTTP read after the command for `zone` can show.
    /// 0 if no HTTP read has what the command changes.
    pub(crate) const fn after(zone: Zone, command: &Command<'_>) -> ReadBits {
        match command {
            Command::PowerOn
            | Command::PowerStandby
            | Command::DevicePowerOn
            | Command::DevicePowerStandby => Self::Power.bit(),
            Command::VolumeUp | Command::VolumeDown | Command::SetVolume(_) | Command::Mute(_) => {
                Self::Volume.bit()
            }
            // A quick select changes the source. The receiver keeps a sound
            // mode for each source of the main zone.
            Command::SelectSource(_)
            | Command::SetZoneSetting(ZoneSettingValue::QuickSelect(_)) => {
                if matches!(zone, Zone::Main) {
                    Self::Source.bit() | Self::SourceSoundMode.bit()
                } else {
                    Self::Source.bit()
                }
            }
            Command::SelectSoundMode(_) | Command::SoundModeNext | Command::SoundModePrevious => {
                Self::SoundMode.bit()
            }
            // The device read has the dimmer, eco and auto standby only.
            Command::SetDeviceSetting(
                DeviceSettingValue::Dimmer(_)
                | DeviceSettingValue::DimmerNext
                | DeviceSettingValue::EcoMode(_),
            )
            | Command::SetZoneSetting(ZoneSettingValue::AutoStandby(_)) => Self::Device.bit(),
            // These commands are of the main zone, whatever the zone of the
            // call.
            Command::ToneControl(_)
            | Command::SetBass(_)
            | Command::BassUp
            | Command::BassDown
            | Command::SetTreble(_)
            | Command::TrebleUp
            | Command::TrebleDown => Self::Tone.bit(),
            Command::DynamicEq(_)
            | Command::SetMultiEq(_)
            | Command::SetReferenceLevelOffset(_)
            | Command::SetDynamicVolume(_) => Self::Audyssey.bit(),
            // The tuner page has the band and frequency of the analog tuner
            // only. Tuning mode, leaving or storing a preset, DAB settings and
            // HD Radio leave them as they are.
            Command::Tuner(
                TunerCommand::FrequencyUp
                | TunerCommand::FrequencyDown
                | TunerCommand::Frequency(_)
                | TunerCommand::Band(_)
                | TunerCommand::PresetUp
                | TunerCommand::PresetDown
                | TunerCommand::Preset(_)
                | TunerCommand::LetteredPreset(_),
            ) => Self::Tuner.bit(),
            Command::SetVideoSetting(VideoSettingValue::HdmiOutput(_)) => Self::HdmiOutput.bit(),
            _ => 0,
        }
    }

    pub(crate) const fn bit(self) -> ReadBits {
        1 << self as ReadBits
    }

    /// The values that the receiver shows late: power, the source and the
    /// sound mode.
    pub(crate) const SLOW: [Self; 3] = [Self::Power, Self::Source, Self::SoundMode];

    /// The bit of the values that a change of this setting shows. 0 if the
    /// setting is not one of the late values.
    pub(crate) const fn of_setting(setting: Setting) -> ReadBits {
        match setting {
            Setting::Power => Self::Power.bit(),
            Setting::Source => Self::Source.bit(),
            Setting::SoundMode => Self::SoundMode.bit(),
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use denon_marantz_proto::{
        AutoStandby, DimmerMode, EcoMode, HdmiOutput, Source, TunerFrequency,
    };

    use super::*;

    #[test]
    fn power_volume_and_source_reads_are_of_one_zone() {
        let (power, device) = (Reads::Power.bit(), Reads::Device.bit());
        let zone_reads = Reads::Volume.bit() | Reads::Source.bit();
        assert_eq!(Reads::of_one_zone(&Command::VolumeUp), zone_reads | power);
        assert_eq!(Reads::of_one_zone(&Command::PowerOn), zone_reads | power);
        assert_eq!(Reads::of_one_zone(&Command::DevicePowerOn), zone_reads);
        assert_eq!(Reads::of_one_zone(&Command::DevicePowerStandby), zone_reads);
        // Auto standby is a setting of each zone. Dimmer and eco are not.
        assert_eq!(
            Reads::of_one_zone(&Command::SetZoneSetting(ZoneSettingValue::AutoStandby(
                AutoStandby::Off
            ))),
            zone_reads | power | device
        );
        assert_eq!(
            Reads::of_one_zone(&Command::SetDeviceSetting(DeviceSettingValue::DimmerNext)),
            zone_reads | power
        );
    }

    #[test]
    fn the_path_has_the_text_of_the_command() {
        assert_eq!(http_path("PWON\r"), "/goform/formiPhoneAppDirect.xml?PWON");
        assert_eq!(
            http_path("MSDOLBY DIGITAL\r"),
            "/goform/formiPhoneAppDirect.xml?MSDOLBY%20DIGITAL"
        );
        assert_eq!(
            http_path("PSMULTEQ:BYP.LR\r"),
            "/goform/formiPhoneAppDirect.xml?PSMULTEQ:BYP.LR"
        );
        // Characters with a meaning in a URL, and text that is not ASCII.
        assert_eq!(
            http_path("NAME a&b=c#d%e+f é\r"),
            "/goform/formiPhoneAppDirect.xml?NAME%20a%26b%3Dc%23d%25e%2Bf%20%C3%A9"
        );
    }

    #[test]
    fn commands_say_what_to_read_afterwards() {
        let main = |command| Reads::after(Zone::Main, &command);
        let (source, sound_mode) = (Reads::Source.bit(), Reads::SoundMode.bit());
        let with_source = Reads::SourceSoundMode.bit();
        assert_eq!(main(Command::PowerOn), Reads::Power.bit());
        assert_eq!(main(Command::VolumeUp), Reads::Volume.bit());
        assert_eq!(main(Command::Mute(true)), Reads::Volume.bit());
        // The main zone has a sound mode for each source.
        assert_eq!(
            main(Command::SelectSource(&Source::Game)),
            source | with_source
        );
        let quick_select = Command::SetZoneSetting(ZoneSettingValue::QuickSelect(1));
        assert_eq!(main(quick_select), source | with_source);
        for zone in [Zone::Zone2, Zone::Zone3] {
            assert_eq!(
                Reads::after(zone, &Command::SelectSource(&Source::Game)),
                source
            );
            assert_eq!(Reads::after(zone, &quick_select), source);
        }
        assert_eq!(
            main(Command::SetZoneSetting(ZoneSettingValue::StoreQuickSelect(
                1
            ))),
            0
        );
        assert_eq!(main(Command::SelectSoundMode("MOVIE")), sound_mode);
        assert_eq!(main(Command::SoundModeNext), sound_mode);
        assert_eq!(main(Command::SoundModePrevious), sound_mode);
        assert_eq!(main(Command::BassUp), Reads::Tone.bit());
        assert_eq!(main(Command::DynamicEq(true)), Reads::Audyssey.bit());
        assert_eq!(
            main(Command::Tuner(TunerCommand::FrequencyUp)),
            Reads::Tuner.bit()
        );
        let frequency = TunerFrequency::from_hundredths(10_550).expect("valid frequency");
        assert_eq!(
            main(Command::Tuner(TunerCommand::Frequency(frequency))),
            Reads::Tuner.bit()
        );
        assert_eq!(
            main(Command::Tuner(TunerCommand::LetteredPreset(9))),
            Reads::Tuner.bit()
        );
        assert_eq!(main(Command::Tuner(TunerCommand::StorePreset(1))), 0);
        assert_eq!(
            main(Command::Tuner(TunerCommand::Mode(
                denon_marantz_proto::TunerMode::Manual
            ))),
            0
        );
        assert_eq!(main(Command::Tuner(TunerCommand::PresetOff)), 0);
        assert_eq!(
            main(Command::Tuner(TunerCommand::DabDrc(
                denon_marantz_proto::DabDrc::Off
            ))),
            0
        );
        assert_eq!(
            main(Command::Tuner(TunerCommand::DabStationOrder(
                denon_marantz_proto::DabStationOrder::Multiplex
            ))),
            0
        );
        assert_eq!(
            main(Command::Tuner(TunerCommand::StoreLetteredPreset(1))),
            0
        );
        assert_eq!(main(Command::Tuner(TunerCommand::HdStorePreset(1))), 0);
        assert_eq!(main(Command::Tuner(TunerCommand::HdFrequencyUp)), 0);
        assert_eq!(main(Command::Tuner(TunerCommand::HdPreset(1))), 0);
        assert_eq!(
            main(Command::Tuner(TunerCommand::HdMode(
                denon_marantz_proto::HdTuningMode::Manual
            ))),
            0
        );
        assert_eq!(main(Command::Play), 0);
        assert_eq!(
            main(Command::SetVideoSetting(VideoSettingValue::HdmiOutput(
                HdmiOutput::Hdmi1
            ))),
            Reads::HdmiOutput.bit()
        );
        // Tone control and Audyssey commands are of the main zone, whatever
        // the zone of the call.
        assert_eq!(
            Reads::after(Zone::Zone2, &Command::BassUp),
            Reads::Tone.bit()
        );
        assert_eq!(
            Reads::after(Zone::Zone2, &Command::DynamicEq(true)),
            Reads::Audyssey.bit()
        );
        assert_eq!(
            Reads::after(Zone::Zone2, &Command::VolumeUp),
            Reads::Volume.bit()
        );
    }

    #[test]
    fn the_device_read_follows_only_the_settings_that_it_has() {
        let device = |value| Reads::after(Zone::Main, &Command::SetDeviceSetting(value));
        assert_eq!(
            device(DeviceSettingValue::Dimmer(DimmerMode::Off)),
            Reads::Device.bit()
        );
        assert_eq!(device(DeviceSettingValue::DimmerNext), Reads::Device.bit());
        assert_eq!(
            device(DeviceSettingValue::EcoMode(EcoMode::Auto)),
            Reads::Device.bit()
        );
        assert_eq!(
            Reads::after(
                Zone::Zone2,
                &Command::SetZoneSetting(ZoneSettingValue::AutoStandby(AutoStandby::Off))
            ),
            Reads::Device.bit()
        );
        assert_eq!(device(DeviceSettingValue::RemoteLock(true)), 0);
        assert_eq!(device(DeviceSettingValue::BluetoothTransmitter(true)), 0);
        assert_eq!(device(DeviceSettingValue::RestartNetwork), 0);
        assert_eq!(device(DeviceSettingValue::Favorite(1)), 0);
    }

    #[test]
    fn each_read_has_its_own_bit() {
        let bits: Vec<ReadBits> = [
            Reads::Power,
            Reads::Volume,
            Reads::Source,
            Reads::SoundMode,
            Reads::SourceSoundMode,
            Reads::Device,
            Reads::Tone,
            Reads::Audyssey,
            Reads::Tuner,
            Reads::HdmiOutput,
            Reads::Settings,
            Reads::SlowSettings,
        ]
        .iter()
        .map(|reads| reads.bit())
        .collect();
        assert_eq!(bits, [1, 2, 4, 8, 16, 32, 64, 128, 256, 512, 1024, 2048]);
    }
}
