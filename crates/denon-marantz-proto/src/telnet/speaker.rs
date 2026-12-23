//! Tells which commands change a speaker setting, select a speaker preset or
//! select a Dirac Live filter slot. A program can treat these commands in its
//! own way, for example ask the user first.
//!
//! Each function takes one command. Split a text with several commands first:
//! the line ends inside a text are dropped like other white space.

use super::Command;
use crate::sound_settings::SoundSettingValue;
use crate::values::DiracFilter;

/// Starts of the commands that change a speaker setting, next to the channel
/// levels (`CV`) and the subwoofers (`PSSWR`), which have rules of their own.
/// Programs act on this list: a change needs the approval of the maintainers.
const SPEAKER_STARTS: [&[u8]; 6] = [b"PSSWL", b"PSCLV", b"PSFH:", b"PSSB:", b"PSBSC", b"PSDIL"];

/// Most letters of a channel name in front of the `?` of a channel level
/// query, for example `CVSBL ?`.
const MAX_CHANNEL_LETTERS: usize = 3;

/// The bytes of `line` without ASCII white space, in upper case.
fn bytes(line: &str) -> impl Iterator<Item = u8> + Clone {
    line.bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .map(|byte| byte.to_ascii_uppercase())
}

/// The rest of `text` after `start`. `None` if `text` does not start with it.
fn after<I: Iterator<Item = u8>>(mut text: I, start: &[u8]) -> Option<I> {
    for expected in start {
        if text.next()? != *expected {
            return None;
        }
    }
    Some(text)
}

/// Tells if `rest`, the text after the start of a command, makes a query: at
/// most `letters` upper case letters, at most one digit, and then `?` as the
/// last byte.
fn is_query_rest(rest: impl Iterator<Item = u8>, letters: usize) -> bool {
    let mut rest = rest.peekable();
    for _ in 0..letters {
        if rest.next_if(u8::is_ascii_uppercase).is_none() {
            break;
        }
    }
    let _ = rest.next_if(u8::is_ascii_digit);
    rest.next() == Some(b'?') && rest.next().is_none()
}

/// Returns true if a command line changes a speaker setting.
///
/// These lines count:
///
/// - `CV`: the channel levels and `CVZRL`, the reset of all channel levels. The tactile transducer
///   channel (`CVTTR`) and `CVSW ON` do not count.
/// - `PSSWL`: the subwoofer levels and the subwoofer level adjust.
/// - `PSCLV`: the center level.
/// - `PSFH:`: the front height output.
/// - `PSSB:`: the mode of the surround back speakers.
/// - `PSBSC`: bass sync.
/// - `PSDIL`: the dialog level and the dialog level adjust.
/// - `PSSWR OFF`: the subwoofers off. Other values of `PSSWR` do not count.
///
/// ASCII white space and the case of the letters do not count. A query does
/// not count: the name, at most one digit (for `CV` at most three letters in
/// front of it, for example a channel name) and `?` as the last byte, for
/// example `PSSWL2 ?` or `CVFL ?`. A line with a value in front of the `?`,
/// such as `CVFL 50?`, is no query. `CVZRL` counts with any text after it,
/// also `CVZRL ?`. A line that goes on with an unknown text counts.
///
/// The channel levels of zone 2 and zone 3 (`Z2CV`, `Z3CV`) do not count. A
/// remote key that changes a speaker setting in the setup menu is not found.
///
/// [`Command::changes_speaker_setting`] gives the same answer for a typed
/// command. The function does not allocate.
#[must_use]
pub fn changes_speaker_setting(line: &str) -> bool {
    let text = bytes(line);
    if let Some(rest) = after(text.clone(), b"CV") {
        if after(rest.clone(), b"ZRL").is_some() {
            return true;
        }
        if after(rest.clone(), b"TTR").is_some() || rest.clone().eq(*b"SWON") {
            return false;
        }
        return !is_query_rest(rest, MAX_CHANNEL_LETTERS);
    }
    if let Some(rest) = after(text.clone(), b"PSSWR") {
        return after(rest, b"OFF").is_some();
    }
    SPEAKER_STARTS
        .iter()
        .any(|start| after(text.clone(), start).is_some_and(|rest| !is_query_rest(rest, 0)))
}

/// Returns true if a command line selects a speaker preset: it starts with
/// `SPPR`, and the rest is not `?`.
///
/// ASCII white space and the case of the letters do not count. A line with
/// an unknown value or with no value counts, also with a `?` after the value.
///
/// [`Command::selects_speaker_preset`] gives the same answer for a typed
/// command. The function does not allocate.
#[must_use]
pub fn selects_speaker_preset(line: &str) -> bool {
    after(bytes(line), b"SPPR").is_some_and(|rest| !rest.eq(*b"?"))
}

/// Returns true if a command line selects a Dirac Live filter slot: it starts
/// with `PSDIRAC`, and the rest is not `OFF` and not `?`.
///
/// ASCII white space and the case of the letters do not count. A line with
/// an unknown value or with no value counts.
///
/// [`Command::selects_dirac_slot`] gives the same answer for a typed command.
/// The function does not allocate.
#[must_use]
pub fn selects_dirac_slot(line: &str) -> bool {
    after(bytes(line), b"PSDIRAC").is_some_and(|rest| !rest.clone().eq(*b"OFF") && !rest.eq(*b"?"))
}

impl Command<'_> {
    /// Returns true if the command changes a speaker setting. The answer is
    /// the one that [`changes_speaker_setting`] gives for the line of the
    /// command, in each zone and for each brand. No text is written. A
    /// command that has no line, for example with a value out of range, is
    /// answered by its kind, and [`Command::Raw`] by its text.
    #[must_use]
    pub fn changes_speaker_setting(&self) -> bool {
        match *self {
            Self::SetChannelVolume(_) => true,
            Self::SetSoundSetting(value) => value.changes_speaker_setting(),
            Self::Raw(text) => changes_speaker_setting(text),
            _ => false,
        }
    }

    /// Returns true if the command selects a speaker preset. The answer is
    /// the one that [`selects_speaker_preset`] gives for the line of the
    /// command. No text is written.
    #[must_use]
    pub fn selects_speaker_preset(&self) -> bool {
        match *self {
            Self::SetSoundSetting(value) => matches!(value, SoundSettingValue::SpeakerPreset(_)),
            Self::Raw(text) => selects_speaker_preset(text),
            _ => false,
        }
    }

    /// Returns true if the command selects a Dirac Live filter slot. The
    /// answer is the one that [`selects_dirac_slot`] gives for the line of
    /// the command. No text is written.
    #[must_use]
    pub fn selects_dirac_slot(&self) -> bool {
        match *self {
            Self::SetDiracFilter(filter) => filter != DiracFilter::Off,
            Self::Raw(text) => selects_dirac_slot(text),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brand::Brand;
    use crate::channel::{Channel, ChannelLevel, ChannelVolumeCommand};
    use crate::device_settings::DeviceSettingValue;
    use crate::remote_key::RemoteKey;
    use crate::sound_settings::SoundStep;
    use crate::tone::ToneLevel;
    use crate::values::{
        DimmerMode, EffectSpeakerSelection, FrontSpeakers, SpeakerPreset, SurroundBackMode,
    };
    use crate::volume::Volume;
    use crate::zone::Zone;
    use crate::zone_settings::ZoneSettingValue;

    #[test]
    fn lines_that_change_a_speaker_setting() {
        for line in [
            "PSSWR OFF",
            "psswr off",
            " PSSWR  OFF ",
            "PSSWROFF",
            "PSSWR OFFX",
            "PSSWR OFF\r",
            "CVSWONX",
            "CVFL12 UP",
            "CV\tFL\nUP",
            "CVZRLX",
            "CV\u{c4} 50",
            "CVSW OFF",
            "cvswoff",
            "CVSW UP",
            "CVSW2 DOWN",
            "CVSW 50",
            "CVFL UP",
            "CVC 505",
            "CVZRL",
            "CV",
            "PSSWL ON",
            "PSSWL OFF",
            "PSSWL 50",
            "PSSWL2 UP",
            "PSSWL",
            "PSCLV 50",
            "PSCLV UP",
            "PSFH:ON",
            "psfh:off",
            "PSSB:MTRX ON",
            "PSSB:OFF",
            "PSBSC 08",
            "PSBSC UP",
            "PSDIL ON",
            "PSDIL OFF",
            "psdil 50",
            "PSDIL UP",
        ] {
            assert!(changes_speaker_setting(line), "{line:?}");
        }
    }

    #[test]
    fn a_value_in_front_of_the_question_mark_is_no_query() {
        for line in [
            "PSSWR OFF?",
            "PSSWR OFF ?",
            "CVFL 50?",
            "CVFL UP?",
            "CVSW OFF?",
            "CVSW2 50?",
            "CVTFLX ?",
            "CVSW ON?",
            "CVFL12?",
            "CV??",
            "CV\u{c4} ?",
            "PSSWL 50?",
            "PSSWL OFF?",
            "PSFH:ON?",
            "PSDIL ON?",
            "PSBSC 08?",
            "PSCLV ??",
            "CVZRL?",
            "CVZRL ?",
            "cvzrl ?",
        ] {
            assert!(changes_speaker_setting(line), "{line:?}");
        }
    }

    #[test]
    fn lines_that_change_no_speaker_setting() {
        for line in [
            "PSSWR ON",
            "PSSWR2 OFF",
            "PSSWR",
            "PSSWR OF",
            "CVTTRX",
            "CVTTR",
            "CV SW ON",
            "MVUP\rCVFL UP",
            "CVSW ON",
            "cvsw on",
            "SPPR 1",
            "SPPR 2",
            "PSDIRAC OFF",
            "PSSPV ON",
            "PSLFE 05",
            "PSIMAXSWM OFF",
            "PSDIC 05",
            "PSDIM 3",
            "PSDEH MED",
            "PSSP:FH",
            "PSSP:OFF",
            "CVTTR ON",
            "CVTTR OFF",
            "cvttr up",
            "CVTTR 50",
            "SSTTR OFF",
            "Z2CVFL UP",
            "MVUP",
            "C",
            "PSSW",
            "\u{a0}CVFL UP",
            "",
        ] {
            assert!(!changes_speaker_setting(line), "{line:?}");
        }
    }

    #[test]
    fn queries_change_no_speaker_setting() {
        for line in [
            "PSSWR ?",
            "CV?",
            "cv ?",
            "PSSWL ?",
            "PSCLV ?",
            "PSFH: ?",
            "PSSB: ?",
            "PSBSC ?",
            "PSDIL ?",
            "CVTTR ?",
            "CVFL?",
            "CVSBL ?",
            "CVSW2 ?",
            "CV1?",
            "PSSWL2?",
            "PSSWR ON?",
            "CV?\r",
        ] {
            assert!(!changes_speaker_setting(line), "{line:?}");
        }
    }

    #[test]
    fn lines_that_select_a_speaker_preset() {
        for line in [
            "SPPR 1", "SPPR 2", " sppr 2 ", "SP PR 1", "SPPR", "SPPR 3", "SPPR 1?", "SPPR 2?",
            "SPPR ?1", "SPPR ??",
        ] {
            assert!(selects_speaker_preset(line), "{line:?}");
        }
        for line in [
            "SPPR ?",
            "SPPR?",
            " sppr ? ",
            "SPP",
            "PSDIRAC 1",
            "",
            "PSSWR OFF",
        ] {
            assert!(!selects_speaker_preset(line), "{line:?}");
        }
    }

    #[test]
    fn lines_that_select_a_dirac_slot() {
        for line in [
            "PSDIRAC 1",
            "PSDIRAC 2",
            "PSDIRAC 3",
            " psdirac 2 ",
            "PSDIRAC3",
            "PSDIRAC 4",
            "PSDIRAC",
            "PSDIRAC OFF?",
            "PSDIRAC 1?",
        ] {
            assert!(selects_dirac_slot(line), "{line:?}");
        }
        for line in [
            "PSDIRAC OFF",
            "psdirac off",
            "PSDIRACOFF",
            "PSDIRAC ?",
            "PSDIRAC?",
            " psdirac ? ",
            "PSDIRA",
            "PSDIL 1",
            "SPPR 2",
            "OPDLS ?",
            "",
        ] {
            assert!(!selects_dirac_slot(line), "{line:?}");
        }
    }

    /// Sound settings and steps: the ones that the three questions tell
    /// apart, and others.
    fn sound_commands() -> Vec<Command<'static>> {
        let level = ChannelLevel::from_half_db(1).unwrap();
        let sound = [
            SoundSettingValue::Subwoofer(true),
            SoundSettingValue::Subwoofer(false),
            SoundSettingValue::SubwooferCv(true),
            SoundSettingValue::SubwooferCv(false),
            SoundSettingValue::SubwooferLevelAdjust(true),
            SoundSettingValue::SubwooferLevelAdjust(false),
            SoundSettingValue::SubwooferLevel { number: 1, level },
            SoundSettingValue::SubwooferLevel { number: 4, level },
            SoundSettingValue::CenterLevel(level),
            SoundSettingValue::BassSync(8),
            SoundSettingValue::DialogLevelAdjust(true),
            SoundSettingValue::DialogLevelAdjust(false),
            SoundSettingValue::DialogLevel(3),
            SoundSettingValue::FrontHeight(true),
            SoundSettingValue::FrontHeight(false),
            SoundSettingValue::TactileTransducer(false),
            SoundSettingValue::TactileLevelUp,
            SoundSettingValue::TactileLowPass(80),
            SoundSettingValue::TactileChannel(true),
            SoundSettingValue::TactileChannel(false),
            SoundSettingValue::TactileChannelLevel(level),
            SoundSettingValue::TactileChannelUp,
            SoundSettingValue::TactileChannelDown,
            SoundSettingValue::LfeLevel(5),
            SoundSettingValue::CenterSpread(true),
            SoundSettingValue::CenterWidth(3),
            SoundSettingValue::SpeakerVirtualizer(true),
            SoundSettingValue::ImaxSubwooferMode(false),
            SoundSettingValue::DialogControl(3),
            SoundSettingValue::Dimension(3),
            SoundSettingValue::DelayTime(30),
            SoundSettingValue::AudioDelay(100),
            SoundSettingValue::EffectSpeakers(EffectSpeakerSelection::FrontHeight),
            SoundSettingValue::FrontSpeakers(FrontSpeakers::Both),
            SoundSettingValue::CenterWidthCew(3),
            SoundSettingValue::Balance(2),
            SoundSettingValue::LfeExternalInput(5),
        ];
        let steps = [
            SoundStep::AudioDelay,
            SoundStep::DelayTime,
            SoundStep::DialogControl,
            SoundStep::Dimension,
            SoundStep::CenterWidth,
            SoundStep::CenterWidthCew,
            SoundStep::LfeLevel,
            SoundStep::BassSync,
            SoundStep::AuroMaticStrength,
            SoundStep::CenterLevel,
            SoundStep::SubwooferLevel(1),
            SoundStep::SubwooferLevel(4),
            SoundStep::EffectLevel,
            SoundStep::CenterImage,
            SoundStep::CenterGain,
            SoundStep::DialogLevel,
            SoundStep::StageWidth,
            SoundStep::StageHeight,
        ];
        let mut commands: Vec<_> = sound.into_iter().map(Command::SetSoundSetting).collect();
        for step in steps {
            commands.push(Command::SetSoundSetting(SoundSettingValue::StepUp(step)));
            commands.push(Command::SetSoundSetting(SoundSettingValue::StepDown(step)));
        }
        commands
    }

    /// Commands of each kind that the three questions tell apart, and
    /// commands of other kinds.
    fn commands() -> Vec<Command<'static>> {
        let level = ChannelLevel::from_half_db(1).unwrap();
        let mut commands = sound_commands();
        commands.extend([
            Command::SetChannelVolume(ChannelVolumeCommand::ResetAll),
            Command::SetZoneSetting(ZoneSettingValue::BassUp),
            Command::SetZoneSetting(ZoneSettingValue::LeftLevel(1)),
            Command::SetZoneSetting(ZoneSettingValue::RightLevelUp),
            Command::PowerOn,
            Command::VolumeUp,
            Command::SetVolume(Volume::from_db_rounded(-40.0).unwrap()),
            Command::Mute(true),
            Command::SelectSoundMode("STEREO"),
            Command::ToneControl(true),
            Command::SetBass(ToneLevel::from_db(2).unwrap()),
            Command::DynamicEq(false),
            Command::Lfc(true),
            Command::CursorUp,
            Command::SetDeviceSetting(DeviceSettingValue::Dimmer(DimmerMode::Bright)),
            Command::RemoteKey(RemoteKey::PageUp),
            Command::Raw("CVFL UP"),
            Command::Raw("cvfl ?"),
            Command::Raw("PSSWR OFF"),
            Command::Raw("PSSWR ON"),
            Command::Raw("SPPR 2"),
            Command::Raw("SPPR ?"),
            Command::Raw("PSDIRAC 2"),
            Command::Raw("PSDIRAC OFF"),
            Command::Raw("MVUP"),
        ]);
        for channel in Channel::ALL {
            for change in [
                ChannelVolumeCommand::Set(*channel, level),
                ChannelVolumeCommand::Up(*channel),
                ChannelVolumeCommand::Down(*channel),
            ] {
                commands.push(Command::SetChannelVolume(change));
            }
        }
        for mode in SurroundBackMode::ALL {
            let value = SoundSettingValue::SurroundBackMode(*mode);
            commands.push(Command::SetSoundSetting(value));
        }
        for preset in SpeakerPreset::ALL {
            let value = SoundSettingValue::SpeakerPreset(*preset);
            commands.push(Command::SetSoundSetting(value));
        }
        for filter in DiracFilter::ALL {
            commands.push(Command::SetDiracFilter(*filter));
        }
        commands
    }

    #[test]
    fn a_command_and_its_line_give_the_same_answer() {
        let mut line = String::new();
        for command in commands() {
            let mut written = false;
            for brand in [Brand::Denon, Brand::Marantz] {
                for zone in [Zone::Main, Zone::Zone2, Zone::Zone3] {
                    line.clear();
                    if command.write_line(brand, zone, &mut line).is_err() {
                        continue;
                    }
                    written = true;
                    assert_eq!(
                        command.changes_speaker_setting(),
                        changes_speaker_setting(&line),
                        "{command:?} {line:?}"
                    );
                    assert_eq!(
                        command.selects_speaker_preset(),
                        selects_speaker_preset(&line),
                        "{command:?} {line:?}"
                    );
                    assert_eq!(
                        command.selects_dirac_slot(),
                        selects_dirac_slot(&line),
                        "{command:?} {line:?}"
                    );
                }
            }
            // The command has a line for at least one brand and zone.
            assert!(written, "{command:?}");
        }
    }

    #[test]
    fn typed_commands_give_each_answer() {
        let level = ChannelLevel::from_half_db(1).unwrap();
        let speaker = [
            Command::SetChannelVolume(ChannelVolumeCommand::ResetAll),
            Command::SetChannelVolume(ChannelVolumeCommand::Up(Channel::Center)),
            Command::SetSoundSetting(SoundSettingValue::Subwoofer(false)),
            Command::SetSoundSetting(SoundSettingValue::SubwooferCv(false)),
            Command::SetSoundSetting(SoundSettingValue::CenterLevel(level)),
            Command::SetSoundSetting(SoundSettingValue::StepUp(SoundStep::BassSync)),
        ];
        for command in speaker {
            assert!(command.changes_speaker_setting(), "{command:?}");
            assert!(!command.selects_speaker_preset(), "{command:?}");
            assert!(!command.selects_dirac_slot(), "{command:?}");
        }
        let other = [
            Command::SetSoundSetting(SoundSettingValue::Subwoofer(true)),
            Command::SetSoundSetting(SoundSettingValue::SubwooferCv(true)),
            Command::SetSoundSetting(SoundSettingValue::TactileChannel(false)),
            Command::SetSoundSetting(SoundSettingValue::StepUp(SoundStep::LfeLevel)),
            Command::SetZoneSetting(ZoneSettingValue::LeftLevelUp),
            Command::SetDiracFilter(DiracFilter::Off),
        ];
        for command in other {
            assert!(!command.changes_speaker_setting(), "{command:?}");
            assert!(!command.selects_speaker_preset(), "{command:?}");
            assert!(!command.selects_dirac_slot(), "{command:?}");
        }
        let preset = Command::SetSoundSetting(SoundSettingValue::SpeakerPreset(SpeakerPreset::Two));
        assert!(preset.selects_speaker_preset());
        assert!(!preset.changes_speaker_setting());
        let slot = Command::SetDiracFilter(DiracFilter::Slot2);
        assert!(slot.selects_dirac_slot());
        assert!(!slot.changes_speaker_setting());
    }
}
