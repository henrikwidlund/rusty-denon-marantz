//! Commands that a client sends on telnet.

use core::fmt::Write as _;

use crate::brand::Brand;
use crate::channel::ChannelVolumeCommand;
use crate::containment::ContainmentAmount;
use crate::device_settings::DeviceSettingValue;
use crate::error::{Argument, Error};
use crate::network_audio::NetworkAudioCommand;
use crate::picture::PictureSettingValue;
use crate::remote_key::{RemoteKey, write_denon_code, write_marantz_code};
use crate::shared::on_off_code;
use crate::sound_settings::SoundSettingValue;
use crate::source::Source;
use crate::text::reject_control;
use crate::tone::ToneLevel;
use crate::tuner::TunerCommand;
use crate::values::{
    DiracFilter, DynamicVolume, InputMode, MultiEq, ReferenceLevelOffset, Trigger,
};
use crate::video::VideoSettingValue;
use crate::volume::Volume;
use crate::zone::Zone;
use crate::zone_settings::ZoneSettingValue;

/// Most bytes of one command, with the carriage return at its end. The
/// protocol specs say: "Communication data length: 135 bytes (maximum)".
pub const MAX_LINE_LEN: usize = 135;

/// A telnet command.
///
/// Commands that depend on the zone are encoded with the zone given to
/// [`Command::write_line`]. The receiver answers a command with the same
/// events as for any other change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Command<'a> {
    /// Turns the zone on.
    PowerOn,
    /// Puts the zone in standby.
    PowerStandby,
    /// Turns the whole receiver on.
    DevicePowerOn,
    /// Puts the whole receiver in standby.
    DevicePowerStandby,
    /// Raises the volume by one step.
    VolumeUp,
    /// Lowers the volume by one step.
    VolumeDown,
    /// Sets the volume. Zone 2 and zone 3 take whole dB only: a half step is
    /// raised to the next whole dB.
    SetVolume(Volume),
    /// Mutes (`true`) or unmutes (`false`).
    Mute(bool),
    /// Selects a source. Returns [`Error::NoTelnetSource`] for a source
    /// without a telnet name, see [`Source::select_text`], and for a source
    /// with the select text `SOURCE` ([`Source::MainSource`]) in the main
    /// zone.
    SelectSource(&'a Source),
    /// Selects a sound mode by name, for example `MOVIE`.
    SelectSoundMode(&'a str),
    /// Selects the next sound mode of the list of the receiver.
    SoundModeNext,
    /// Selects the previous sound mode of the list of the receiver.
    SoundModePrevious,
    /// Turns the all zone stereo mode on (`true`) or off (`false`).
    AllZoneStereo(bool),
    /// Turns video select on and takes the video from a source. Returns
    /// [`Error::NoTelnetSource`] for a source without a telnet name, see
    /// [`Source::select_text`].
    VideoSelectSource(&'a Source),
    /// Turns video select on with the video source from before (`SVLAST`).
    /// Receivers from about 2022 only.
    VideoSelectLast,
    /// Selects the source for the recording output (REC SELECT). Returns
    /// [`Error::NoTelnetSource`] for a source without a telnet name, see
    /// [`Source::select_text`]. Older receivers only.
    RecordSource(&'a Source),
    /// Ends REC SELECT: the recording output takes the selected source
    /// (`SRSOURCE`). Older receivers only.
    RecordSourceOff,
    /// Plays (`NS9A`). Only the older protocol specs of Denon and Marantz
    /// list `NS9A`, `NS9B` and `NS9C`. The current specs list none of them,
    /// but the library writes them for all receivers.
    Play,
    /// Pauses (`NS9B`). See [`Command::Play`] for the specs.
    Pause,
    /// Stops (`NS9C`). See [`Command::Play`] for the specs.
    Stop,
    /// Controls the network audio of older receivers.
    NetworkAudio(NetworkAudioCommand),
    /// Moves the cursor up in the menu.
    CursorUp,
    /// Moves the cursor down in the menu.
    CursorDown,
    /// Moves the cursor left in the menu.
    CursorLeft,
    /// Moves the cursor right in the menu.
    CursorRight,
    /// Confirms in the menu.
    CursorEnter,
    /// Goes back in the menu.
    Back,
    /// Shows information.
    Info,
    /// Shows options.
    Options,
    /// Opens (`true`) or closes (`false`) the setup menu.
    SetupMenu(bool),
    /// Shows (`true`) or hides (`false`) `InstaPrevue`, the previews of the
    /// HDMI sources. Older receivers only.
    InstaPrevue(bool),
    /// Shows (`true`) or hides (`false`) the source select menu on the TV.
    /// Older receivers only.
    SourceMenu(bool),
    /// Turns tone control on (`true`) or off (`false`). Bass and treble work
    /// only when it is on. The receiver ignores this with a Dirac Live filter
    /// selected.
    ToneControl(bool),
    /// Sets the bass level of the main zone, from -6 to +6 dB.
    SetBass(ToneLevel),
    /// Raises the bass by one step.
    BassUp,
    /// Lowers the bass by one step.
    BassDown,
    /// Sets the treble level of the main zone, from -6 to +6 dB.
    SetTreble(ToneLevel),
    /// Raises the treble by one step.
    TrebleUp,
    /// Lowers the treble by one step.
    TrebleDown,
    /// Turns Audyssey Dynamic EQ on (`true`) or off (`false`).
    DynamicEq(bool),
    /// Sets the Audyssey MultEQ mode.
    SetMultiEq(MultiEq),
    /// Sets the Audyssey reference level offset. The receiver accepts it only
    /// with Dynamic EQ on.
    SetReferenceLevelOffset(ReferenceLevelOffset),
    /// Sets the Audyssey Dynamic Volume.
    SetDynamicVolume(DynamicVolume),
    /// Turns Audyssey LFC on (`true`) or off (`false`).
    Lfc(bool),
    /// Sets the Audyssey LFC containment amount.
    SetContainmentAmount(ContainmentAmount),
    /// Raises the LFC containment amount by one step.
    ContainmentAmountUp,
    /// Lowers the LFC containment amount by one step.
    ContainmentAmountDown,
    /// Selects a Dirac Live filter.
    SetDiracFilter(DiracFilter),
    /// Turns Auto Lip Sync on (`true`) or off (`false`). The text depends on
    /// the brand.
    AutoLipSync(bool),
    /// Turns a trigger output on (`true`) or off (`false`).
    SetTrigger(Trigger, bool),
    /// Sets the audio input mode of the main zone.
    SetInputMode(InputMode),
    /// Changes the level of a channel of the main zone, or resets all of them.
    SetChannelVolume(ChannelVolumeCommand),
    /// Sets a setting of the whole receiver, for example the dimmer.
    SetDeviceSetting(DeviceSettingValue),
    /// Sets a setting of a zone, for example the sleep timer. The zone given
    /// to [`Command::write_line`] chooses the zone. Returns
    /// [`Error::UnsupportedZone`] for a setting that the zone does not have.
    SetZoneSetting(ZoneSettingValue),
    /// Controls the tuner.
    Tuner(TunerCommand),
    /// Sets a picture setting, for example the picture mode. Receivers up to
    /// about 2020 only.
    SetPictureSetting(PictureSettingValue),
    /// Sets a video setting, for example the video processing mode.
    SetVideoSetting(VideoSettingValue),
    /// Sets a sound setting, for example the room size or the audio delay.
    SetSoundSetting(SoundSettingValue),
    /// Presses a key of the infrared remote, see [`RemoteKey`], also for the
    /// errors.
    RemoteKey(RemoteKey),
    /// Presses a Denon key by its number, for example `945`. The zone gives
    /// the category, so this cannot press a playback key: use
    /// [`Command::RemoteKey`] for those. Returns [`Error::UnsupportedKey`]
    /// for Marantz.
    DenonKeyCode(u16),
    /// Presses a Marantz key by the digits after `RCRC5`, for example
    /// `2708105`. The zone does not change the line. Returns
    /// [`Error::UnsupportedKey`] for Denon, and [`Error::InvalidCommandText`]
    /// if the text is empty, has a character that is not a digit, or makes the
    /// line too long.
    MarantzKeyCode(&'a str),
    /// Sends text as it is, for example a query like `PW?`.
    Raw(&'a str),
}

impl Command<'_> {
    /// Appends the command and the line end to `out`.
    ///
    /// `out` is not changed if this returns an error.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidCommandText`] if text in the command is empty
    /// or has a control character, or if the line is longer than
    /// [`MAX_LINE_LEN`]. Returns [`Error::NoTelnetSource`] for a source
    /// without a telnet name and for the select text `SOURCE`
    /// ([`Source::MainSource`]) as the source of the main zone,
    /// [`Error::ValueOutOfRange`] for a value that the receiver does not
    /// accept, [`Error::UnsupportedKey`] for a remote key that the brand or
    /// the zone does not have, and [`Error::UnsupportedZone`] for a setting
    /// that the zone does not have.
    pub fn write_line(&self, brand: Brand, zone: Zone, out: &mut String) -> Result<(), Error> {
        let start = out.len();
        let mut result = self.write(brand, zone, out);
        if result.is_ok() {
            out.push('\r');
            if out.len() - start > MAX_LINE_LEN {
                result = Err(Error::InvalidCommandText);
            }
        }
        if result.is_err() {
            out.truncate(start);
        }
        result
    }

    fn write(&self, brand: Brand, zone: Zone, out: &mut String) -> Result<(), Error> {
        match *self {
            Self::PowerOn => push_zone(out, zone, "ZM", "ON"),
            Self::PowerStandby => push_zone(out, zone, "ZM", "OFF"),
            Self::DevicePowerOn => out.push_str("PWON"),
            Self::DevicePowerStandby => out.push_str("PWSTANDBY"),
            Self::VolumeUp => push_zone(out, zone, "MV", "UP"),
            Self::VolumeDown => push_zone(out, zone, "MV", "DOWN"),
            Self::SetVolume(volume) => {
                out.push_str(zone_prefix(zone, "MV"));
                // Writing to a `String` cannot fail.
                let _ = write!(out, "{}", zone_volume(volume, zone));
            }
            Self::Mute(true) => push_zone(out, zone, "", "MUON"),
            Self::Mute(false) => push_zone(out, zone, "", "MUOFF"),
            Self::SelectSource(source) => push_zone_source(out, zone, source)?,
            Self::SelectSoundMode(name) => push_name(out, "MS", name)?,
            Self::SoundModeNext => out.push_str("MSRIGHT"),
            Self::SoundModePrevious => out.push_str("MSLEFT"),
            Self::AllZoneStereo(true) => out.push_str("MNZST ON"),
            Self::AllZoneStereo(false) => out.push_str("MNZST OFF"),
            Self::VideoSelectSource(source) => push_source(out, "SV", source)?,
            Self::VideoSelectLast => out.push_str("SVLAST"),
            Self::RecordSource(source) => push_source(out, "SR", source)?,
            Self::RecordSourceOff => out.push_str("SRSOURCE"),
            Self::Play => out.push_str("NS9A"),
            Self::Pause => out.push_str("NS9B"),
            Self::Stop => out.push_str("NS9C"),
            Self::NetworkAudio(command) => command.write(out)?,
            Self::CursorUp => out.push_str("MNCUP"),
            Self::CursorDown => out.push_str("MNCDN"),
            Self::CursorLeft => out.push_str("MNCLT"),
            Self::CursorRight => out.push_str("MNCRT"),
            Self::CursorEnter => out.push_str("MNENT"),
            Self::Back => out.push_str("MNRTN"),
            Self::Info => out.push_str("MNINF"),
            Self::Options => out.push_str("MNOPT"),
            Self::SetupMenu(true) => out.push_str("MNMEN ON"),
            Self::SetupMenu(false) => out.push_str("MNMEN OFF"),
            Self::InstaPrevue(on) => push_on_off(out, "MNPRV ", on),
            Self::SourceMenu(on) => push_on_off(out, "MNSRC ", on),
            Self::ToneControl(true) => out.push_str("PSTONE CTRL ON"),
            Self::ToneControl(false) => out.push_str("PSTONE CTRL OFF"),
            Self::SetBass(level) => push_main_tone(out, "PSBAS", level)?,
            Self::BassUp => out.push_str("PSBAS UP"),
            Self::BassDown => out.push_str("PSBAS DOWN"),
            Self::SetTreble(level) => push_main_tone(out, "PSTRE", level)?,
            Self::TrebleUp => out.push_str("PSTRE UP"),
            Self::TrebleDown => out.push_str("PSTRE DOWN"),
            Self::DynamicEq(true) => out.push_str("PSDYNEQ ON"),
            Self::DynamicEq(false) => out.push_str("PSDYNEQ OFF"),
            Self::SetMultiEq(mode) => {
                out.push_str("PSMULTEQ:");
                out.push_str(mode.telnet_code());
            }
            Self::SetReferenceLevelOffset(offset) => {
                out.push_str("PSREFLEV ");
                out.push_str(offset.telnet_code());
            }
            Self::SetDynamicVolume(volume) => {
                out.push_str("PSDYNVOL ");
                out.push_str(volume.telnet_code());
            }
            Self::Lfc(true) => out.push_str("PSLFC ON"),
            Self::Lfc(false) => out.push_str("PSLFC OFF"),
            Self::SetContainmentAmount(amount) => {
                let _ = write!(out, "PSCNTAMT {amount}");
            }
            Self::ContainmentAmountUp => out.push_str("PSCNTAMT UP"),
            Self::ContainmentAmountDown => out.push_str("PSCNTAMT DOWN"),
            Self::SetDiracFilter(filter) => {
                out.push_str("PSDIRAC ");
                out.push_str(filter.code());
            }
            Self::AutoLipSync(on) => {
                out.push_str(match brand {
                    Brand::Denon => "OPALSSET ",
                    Brand::Marantz => "SSHOSALS ",
                });
                out.push_str(on_off_code(on));
            }
            Self::SetTrigger(trigger, on) => push_trigger(out, trigger, on),
            Self::SetInputMode(mode) => {
                let _ = write!(out, "SD{}", mode.code());
            }
            Self::SetChannelVolume(command) => command.write(out),
            Self::SetVideoSetting(value) => value.write(out),
            Self::SetDeviceSetting(value) => value.write(brand, out)?,
            Self::SetZoneSetting(value) => value.write(brand, zone, out)?,
            Self::SetPictureSetting(value) => value.write(out)?,
            Self::Tuner(command) => command.write(out)?,
            Self::SetSoundSetting(value) => value.write(out)?,
            Self::RemoteKey(key) => key.write(brand, zone, out)?,
            Self::DenonKeyCode(code) => write_denon_code(brand, zone, code, out)?,
            Self::MarantzKeyCode(digits) => write_marantz_code(brand, digits, out)?,
            Self::Raw(text) => {
                check_text(text)?;
                out.push_str(text);
            }
        }
        Ok(())
    }
}

/// Zone 2 and zone 3 take whole dB only.
const fn zone_volume(volume: Volume, zone: Zone) -> Volume {
    match zone {
        Zone::Main => volume,
        Zone::Zone2 | Zone::Zone3 => volume.rounded_up_to_whole_db(),
    }
}

/// Start of a command for a zone. Each kind of command has its own start for
/// the main zone. The other zones use `Z2` and `Z3`.
const fn zone_prefix(zone: Zone, main: &'static str) -> &'static str {
    match zone {
        Zone::Main => main,
        Zone::Zone2 => "Z2",
        Zone::Zone3 => "Z3",
    }
}

fn push_zone(out: &mut String, zone: Zone, main: &'static str, rest: &str) {
    out.push_str(zone_prefix(zone, main));
    out.push_str(rest);
}

/// The main zone takes bass and treble from -6 to +6 dB only.
fn push_main_tone(out: &mut String, name: &str, level: ToneLevel) -> Result<(), Error> {
    if !level.is_main_range() {
        return Err(Error::ValueOutOfRange {
            what: Argument::MainZoneTone,
        });
    }
    let _ = write!(out, "{name} {level}");
    Ok(())
}

fn push_trigger(out: &mut String, trigger: Trigger, on: bool) {
    let _ = write!(out, "TR{} {}", trigger.number(), on_off_code(on));
}

fn push_on_off(out: &mut String, prefix: &str, on: bool) {
    out.push_str(prefix);
    out.push_str(on_off_code(on));
}

/// Appends the prefix and the name, if the name is valid text.
fn push_name(out: &mut String, prefix: &str, name: &str) -> Result<(), Error> {
    check_text(name)?;
    out.push_str(prefix);
    out.push_str(name);
    Ok(())
}

fn push_source(out: &mut String, prefix: &str, source: &Source) -> Result<(), Error> {
    push_name(
        out,
        prefix,
        source.select_text().ok_or(Error::NoTelnetSource)?,
    )
}

/// Writes the source select of a zone. The main zone has no `SOURCE`: any
/// source with this select text is refused there.
fn push_zone_source(out: &mut String, zone: Zone, source: &Source) -> Result<(), Error> {
    let text = source.select_text().ok_or(Error::NoTelnetSource)?;
    if matches!(zone, Zone::Main) && Some(text) == Source::MainSource.telnet_name() {
        return Err(Error::NoTelnetSource);
    }
    push_name(out, zone_prefix(zone, "SI"), text)
}

fn check_text(text: &str) -> Result<(), Error> {
    if text.is_empty() {
        Err(Error::InvalidCommandText)
    } else {
        reject_control(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Channel;

    fn line(command: Command<'_>, zone: Zone) -> String {
        let mut out = String::new();
        command.write_line(Brand::Denon, zone, &mut out).unwrap();
        out
    }

    fn volume(db: f32) -> Volume {
        Volume::from_db_rounded(db).unwrap()
    }

    #[test]
    fn zone_commands_follow_the_zone() {
        let cases: [(Command<'_>, [&str; 3]); 8] = [
            (Command::PowerOn, ["ZMON\r", "Z2ON\r", "Z3ON\r"]),
            (Command::PowerStandby, ["ZMOFF\r", "Z2OFF\r", "Z3OFF\r"]),
            (Command::VolumeUp, ["MVUP\r", "Z2UP\r", "Z3UP\r"]),
            (Command::VolumeDown, ["MVDOWN\r", "Z2DOWN\r", "Z3DOWN\r"]),
            (Command::Mute(true), ["MUON\r", "Z2MUON\r", "Z3MUON\r"]),
            (Command::Mute(false), ["MUOFF\r", "Z2MUOFF\r", "Z3MUOFF\r"]),
            (
                Command::SelectSource(&Source::Game),
                ["SIGAME\r", "Z2GAME\r", "Z3GAME\r"],
            ),
            (
                Command::SetVolume(volume(-37.0)),
                ["MV43\r", "Z243\r", "Z343\r"],
            ),
        ];
        for (command, expected) in cases {
            for (zone, expected) in Zone::ALL.into_iter().zip(expected) {
                assert_eq!(line(command, zone), expected, "{command:?} {zone:?}");
            }
        }
    }

    #[test]
    fn tone_commands_ignore_the_zone() {
        let level = |db| ToneLevel::from_db(db).unwrap();
        let cases = [
            (Command::ToneControl(true), "PSTONE CTRL ON\r"),
            (Command::ToneControl(false), "PSTONE CTRL OFF\r"),
            (Command::SetBass(level(-6)), "PSBAS 44\r"),
            (Command::SetBass(level(0)), "PSBAS 50\r"),
            (Command::BassUp, "PSBAS UP\r"),
            (Command::BassDown, "PSBAS DOWN\r"),
            (Command::SetTreble(level(6)), "PSTRE 56\r"),
            (Command::TrebleUp, "PSTRE UP\r"),
            (Command::TrebleDown, "PSTRE DOWN\r"),
        ];
        for (command, expected) in cases {
            for zone in Zone::ALL {
                assert_eq!(line(command, zone), expected, "{command:?} {zone:?}");
            }
        }
    }

    #[test]
    fn audyssey_and_dirac_commands_ignore_the_zone() {
        let amount = |n| ContainmentAmount::new(n).unwrap();
        let cases = [
            (Command::DynamicEq(true), "PSDYNEQ ON\r"),
            (Command::DynamicEq(false), "PSDYNEQ OFF\r"),
            (Command::SetMultiEq(MultiEq::LrBypass), "PSMULTEQ:BYP.LR\r"),
            (
                Command::SetMultiEq(MultiEq::Reference),
                "PSMULTEQ:AUDYSSEY\r",
            ),
            (
                Command::SetReferenceLevelOffset(ReferenceLevelOffset::Db10),
                "PSREFLEV 10\r",
            ),
            (
                Command::SetDynamicVolume(DynamicVolume::Heavy),
                "PSDYNVOL HEV\r",
            ),
            (Command::Lfc(true), "PSLFC ON\r"),
            (Command::Lfc(false), "PSLFC OFF\r"),
            (Command::SetContainmentAmount(amount(4)), "PSCNTAMT 04\r"),
            (Command::ContainmentAmountUp, "PSCNTAMT UP\r"),
            (Command::ContainmentAmountDown, "PSCNTAMT DOWN\r"),
            (Command::SetDiracFilter(DiracFilter::Off), "PSDIRAC OFF\r"),
            (Command::SetDiracFilter(DiracFilter::Slot2), "PSDIRAC 2\r"),
        ];
        for (command, expected) in cases {
            for zone in Zone::ALL {
                assert_eq!(line(command, zone), expected, "{command:?} {zone:?}");
            }
        }
    }

    #[test]
    fn auto_lip_sync_depends_on_the_brand() {
        let mut out = String::new();
        for (brand, on, off) in [
            (Brand::Denon, "OPALSSET ON\r", "OPALSSET OFF\r"),
            (Brand::Marantz, "SSHOSALS ON\r", "SSHOSALS OFF\r"),
        ] {
            for (value, expected) in [(true, on), (false, off)] {
                out.clear();
                let command = Command::AutoLipSync(value);
                command.write_line(brand, Zone::Main, &mut out).unwrap();
                assert_eq!(out, expected, "{brand:?}");
            }
        }
    }

    #[test]
    fn remote_keys_depend_on_the_brand_and_the_zone() {
        let line = |brand, zone, command: Command<'_>| {
            let mut out = String::new();
            command.write_line(brand, zone, &mut out).map(|()| out)
        };
        let page_up = Command::RemoteKey(RemoteKey::PageUp);
        assert_eq!(
            line(Brand::Denon, Zone::Zone2, page_up).unwrap(),
            "RCKSK0430945\r"
        );
        assert_eq!(
            line(Brand::Marantz, Zone::Main, page_up).unwrap(),
            "RCRC52708105\r"
        );
        assert_eq!(
            line(Brand::Denon, Zone::Main, Command::DenonKeyCode(5)).unwrap(),
            "RCKSK0410005\r"
        );
        assert_eq!(
            line(Brand::Marantz, Zone::Main, Command::MarantzKeyCode("6012")).unwrap(),
            "RCRC56012\r"
        );
        // The longest code fills the line, one more digit is too long.
        let longest = "1".repeat(MAX_LINE_LEN - "RCRC5\r".len());
        let code = Command::MarantzKeyCode(&longest);
        let written = line(Brand::Marantz, Zone::Main, code).map(|text| text.len());
        assert_eq!(written, Ok(MAX_LINE_LEN));
        let too_long = format!("{longest}1");
        let code = Command::MarantzKeyCode(&too_long);
        assert_eq!(
            line(Brand::Marantz, Zone::Main, code),
            Err(Error::InvalidCommandText)
        );
        assert_eq!(
            line(Brand::Marantz, Zone::Zone2, page_up),
            Err(Error::UnsupportedKey)
        );
    }

    #[test]
    fn half_step_volume() {
        assert_eq!(
            line(Command::SetVolume(volume(-36.5)), Zone::Main),
            "MV435\r"
        );
        assert_eq!(
            line(Command::SetVolume(volume(-80.0)), Zone::Main),
            "MV00\r"
        );
        assert_eq!(
            line(Command::SetVolume(volume(18.0)), Zone::Zone2),
            "Z298\r"
        );
    }

    #[test]
    fn zone_2_and_3_volume_is_whole_db() {
        for (zone, prefix) in [(Zone::Zone2, "Z2"), (Zone::Zone3, "Z3")] {
            assert_eq!(
                line(Command::SetVolume(volume(-54.5)), zone),
                format!("{prefix}26\r")
            );
            assert_eq!(
                line(Command::SetVolume(volume(-55.0)), zone),
                format!("{prefix}25\r")
            );
            assert_eq!(
                line(Command::SetVolume(volume(-80.0)), zone),
                format!("{prefix}00\r")
            );
            assert_eq!(
                line(Command::SetVolume(volume(18.0)), zone),
                format!("{prefix}98\r")
            );
        }
    }

    #[test]
    fn zone_independent_commands() {
        let cases = [
            (Command::DevicePowerOn, "PWON\r"),
            (Command::DevicePowerStandby, "PWSTANDBY\r"),
            (Command::SelectSoundMode("MOVIE"), "MSMOVIE\r"),
            (Command::SoundModeNext, "MSRIGHT\r"),
            (Command::SoundModePrevious, "MSLEFT\r"),
            (Command::AllZoneStereo(true), "MNZST ON\r"),
            (Command::AllZoneStereo(false), "MNZST OFF\r"),
            (Command::VideoSelectSource(&Source::Dvd), "SVDVD\r"),
            (Command::VideoSelectLast, "SVLAST\r"),
            (Command::RecordSource(&Source::Cd), "SRCD\r"),
            (Command::RecordSourceOff, "SRSOURCE\r"),
            (Command::SetTrigger(Trigger::One, true), "TR1 ON\r"),
            (Command::SetTrigger(Trigger::Three, false), "TR3 OFF\r"),
            (
                Command::SetChannelVolume(ChannelVolumeCommand::Up(Channel::FrontLeft)),
                "CVFL UP\r",
            ),
            (
                Command::SetChannelVolume(ChannelVolumeCommand::ResetAll),
                "CVZRL\r",
            ),
            (Command::SetInputMode(InputMode::Auto), "SDAUTO\r"),
            (Command::SetInputMode(InputMode::Hdmi), "SDHDMI\r"),
            (Command::SetInputMode(InputMode::Digital), "SDDIGITAL\r"),
            (Command::SetInputMode(InputMode::Analog), "SDANALOG\r"),
            (Command::SetInputMode(InputMode::SevenOneIn), "SD7.1IN\r"),
            (
                Command::SetVideoSetting(VideoSettingValue::VerticalStretch(true)),
                "VSVST ON\r",
            ),
            (Command::Play, "NS9A\r"),
            (Command::Pause, "NS9B\r"),
            (Command::Stop, "NS9C\r"),
            (Command::CursorUp, "MNCUP\r"),
            (Command::CursorDown, "MNCDN\r"),
            (Command::CursorLeft, "MNCLT\r"),
            (Command::CursorRight, "MNCRT\r"),
            (Command::CursorEnter, "MNENT\r"),
            (Command::Back, "MNRTN\r"),
            (Command::Info, "MNINF\r"),
            (Command::Options, "MNOPT\r"),
            (Command::SetupMenu(true), "MNMEN ON\r"),
            (Command::SetupMenu(false), "MNMEN OFF\r"),
            (Command::InstaPrevue(true), "MNPRV ON\r"),
            (Command::InstaPrevue(false), "MNPRV OFF\r"),
            (Command::SourceMenu(true), "MNSRC ON\r"),
            (Command::SourceMenu(false), "MNSRC OFF\r"),
            (Command::NetworkAudio(NetworkAudioCommand::Next), "NS9D\r"),
            (
                Command::NetworkAudio(NetworkAudioCommand::Preset(3)),
                "NSB02\r",
            ),
            (Command::Raw("PSDYNEQ ?"), "PSDYNEQ ?\r"),
        ];
        for (command, expected) in cases {
            for zone in Zone::ALL {
                assert_eq!(line(command, zone), expected, "{command:?}");
            }
        }
    }

    #[test]
    fn appends_to_existing_text() {
        let mut out = String::from("PW?\r");
        Command::Mute(true)
            .write_line(Brand::Denon, Zone::Main, &mut out)
            .unwrap();
        assert_eq!(out, "PW?\rMUON\r");
    }

    #[test]
    fn rejects_empty_text_and_control_characters() {
        for text in ["", "GAME\r", "GAME\nMV99", "A\u{0}B", "\t"] {
            let source = Source::Other(text.into());
            for command in [
                Command::SelectSource(&source),
                Command::SelectSoundMode(text),
                Command::VideoSelectSource(&source),
                Command::RecordSource(&source),
                Command::Raw(text),
            ] {
                let mut out = String::from("KEEP");
                let error = command
                    .write_line(Brand::Denon, Zone::Main, &mut out)
                    .unwrap_err();
                assert_eq!(error, Error::InvalidCommandText, "{text:?}");
                assert!(error.is_invalid_input());
                assert_eq!(out, "KEEP");
            }
        }
    }

    #[test]
    fn rejects_a_line_longer_than_the_limit() {
        let longest = "A".repeat(MAX_LINE_LEN - 1);
        let mut out = String::from("KEEP");
        Command::Raw(&longest)
            .write_line(Brand::Denon, Zone::Main, &mut out)
            .unwrap();
        assert_eq!(out.len() - "KEEP".len(), MAX_LINE_LEN);
        assert!(out.ends_with("A\r"));

        let too_long = "A".repeat(MAX_LINE_LEN);
        let source = Source::Other(too_long.as_str().into());
        for command in [
            Command::Raw(&too_long),
            Command::SelectSoundMode(&too_long),
            Command::SelectSource(&source),
        ] {
            let mut out = String::from("KEEP");
            let error = command
                .write_line(Brand::Denon, Zone::Main, &mut out)
                .unwrap_err();
            assert_eq!(error, Error::InvalidCommandText);
            assert!(error.is_invalid_input());
            assert_eq!(out, "KEEP");
        }
        // Two bytes for each character: the bytes count.
        let wide = "\u{e4}".repeat(MAX_LINE_LEN / 2 + 1);
        assert!(wide.chars().count() < MAX_LINE_LEN);
        assert_eq!(
            Command::Raw(&wide).write_line(Brand::Denon, Zone::Main, &mut String::new()),
            Err(Error::InvalidCommandText)
        );
    }

    #[test]
    fn sources_without_a_telnet_name_are_refused() {
        for command in [
            Command::SelectSource(&Source::AirPlay),
            Command::VideoSelectSource(&Source::SpotifyConnect),
            Command::RecordSource(&Source::MusicServer),
        ] {
            let mut out = String::from("KEEP");
            let error = command
                .write_line(Brand::Denon, Zone::Main, &mut out)
                .unwrap_err();
            assert_eq!(error, Error::NoTelnetSource);
            assert!(error.is_invalid_input());
            assert_eq!(out, "KEEP");
        }
    }

    #[test]
    fn the_main_zone_refuses_the_main_source() {
        // The select text decides, also for `Source::Other`.
        let other = Source::Other("SOURCE".into());
        for source in [&Source::MainSource, &other] {
            for brand in [Brand::Denon, Brand::Marantz] {
                let mut out = String::from("KEEP");
                let error = Command::SelectSource(source)
                    .write_line(brand, Zone::Main, &mut out)
                    .unwrap_err();
                assert_eq!(error, Error::NoTelnetSource, "{source:?} {brand:?}");
                assert_eq!(out, "KEEP");
            }
        }
        assert_eq!(
            line(Command::SelectSource(&other), Zone::Zone2),
            "Z2SOURCE\r"
        );
        assert_eq!(
            line(Command::SelectSource(&Source::MainSource), Zone::Zone2),
            "Z2SOURCE\r"
        );
        assert_eq!(
            line(Command::SelectSource(&Source::MainSource), Zone::Zone3),
            "Z3SOURCE\r"
        );
        assert_eq!(
            line(Command::VideoSelectSource(&Source::MainSource), Zone::Main),
            "SVSOURCE\r"
        );
        assert_eq!(
            line(Command::RecordSource(&Source::MainSource), Zone::Main),
            "SRSOURCE\r"
        );
    }

    #[test]
    fn accepts_text_with_spaces_and_symbols() {
        assert_eq!(
            line(Command::SelectSource(&Source::SatCbl), Zone::Main),
            "SISAT/CBL\r"
        );
        assert_eq!(
            line(Command::SelectSource(&Source::UsbDirect), Zone::Main),
            "SIUSB DIRECT\r"
        );
        assert_eq!(
            line(
                Command::SelectSource(&Source::Other("NEW".into())),
                Zone::Main
            ),
            "SINEW\r"
        );
        assert_eq!(
            line(Command::SelectSoundMode("DOLBY DIGITAL"), Zone::Main),
            "MSDOLBY DIGITAL\r"
        );
    }
}
