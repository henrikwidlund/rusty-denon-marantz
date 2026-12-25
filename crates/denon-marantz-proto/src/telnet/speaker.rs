//! Tells which commands change a speaker setting, select a speaker preset,
//! select a Dirac Live filter slot, turn the main zone on or select the source
//! of the main zone. A program can treat these commands in its own way, for
//! example ask the user first.
//!
//! The reason is Dirac Live. While a filter is active, a receiver changes a
//! speaker setting in its own menu only after a warning, but it takes some
//! of these commands without one. After the subwoofers were turned off, a
//! Denon AVC-A10H reported all filter slots as empty and ignored a filter
//! selection until it was powered off and on. The filter can change with the
//! speaker preset, the filter slot and the power of the main zone. A source
//! select can turn the main zone on.
//!
//! Each function takes one command. Split a text with several commands first:
//! the line ends inside a text are dropped like other white space.

use super::Command;
use crate::channel::{Channel, Subwoofer};
use crate::sound_settings::SoundSettingValue;
use crate::values::DiracFilter;
use crate::zone::Zone;

/// Starts of the commands that change a speaker setting, next to the channel
/// levels (`CV`) and the subwoofers (`PSSWR`), which have rules of their own.
/// Programs act on this list: a change needs the approval of the maintainers.
const SPEAKER_STARTS: [&[u8]; 6] = [b"PSSWL", b"PSCLV", b"PSFH:", b"PSSB:", b"PSBSC", b"PSDIL"];

/// Starts of the commands that turn the main zone on.
const MAIN_ZONE_ON_STARTS: [&[u8]; 2] = [b"PWON", b"ZMON"];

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

/// Tells if `rest` is one of `names` and then `?` as the last byte.
fn is_query_of<'a>(
    rest: &(impl Iterator<Item = u8> + Clone),
    mut names: impl Iterator<Item = &'a str>,
) -> bool {
    names.any(|name| after(rest.clone(), name.as_bytes()).is_some_and(|end| end.eq(*b"?")))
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
/// not count: one of the starts and `?` as the last byte, for example
/// `PSCLV ?` or `CV?`. `CV` can have the code of a [`Channel`] in front of
/// the `?` (`CVFL ?`, `CVSW2 ?`), and `PSSWL` the digit of a [`Subwoofer`]
/// (`PSSWL2 ?`). Every other line of the list above with a `?` counts, for
/// example `CVFL 50?`, `CVC UP?`, `PSBSC 8?`, `PSSWL 5?` and the query of a
/// channel that the library does not know. White space does not count, so
/// `PSSWL 2?` reads like `PSSWL2 ?` and `CVSW 2?` like `CVSW2 ?`: both are
/// queries. `CVZRL` counts with any text after it, also `CVZRL ?`. A line that
/// goes on with an unknown text counts.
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
        let channels = Channel::ALL.iter().map(|channel| channel.code());
        return !rest.clone().eq(*b"?") && !is_query_of(&rest, channels);
    }
    if let Some(rest) = after(text.clone(), b"PSSWR") {
        return after(rest, b"OFF").is_some();
    }
    // The codes of the subwoofers start with `SWL`.
    let subwoofers = Subwoofer::ALL.iter().map(|subwoofer| subwoofer.code());
    if after(text.clone(), b"PS").is_some_and(|rest| is_query_of(&rest, subwoofers)) {
        return false;
    }
    SPEAKER_STARTS
        .iter()
        .any(|start| after(text.clone(), start).is_some_and(|rest| !rest.eq(*b"?")))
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

/// Returns true if a command line turns the main zone on: it starts with
/// `PWON` or `ZMON`.
///
/// ASCII white space and the case of the letters do not count. A line that
/// goes on with an unknown text counts, also with a `?` at the end. Power
/// off, a query (`PW?`, `ZM?`) and the power commands of zone 2 and zone 3
/// do not count. A command that can turn the main zone on as a side effect
/// is not found, for example a remote key. For a source select, ask
/// [`selects_main_source`].
///
/// [`Command::turns_main_zone_on`] gives the same answer for a typed command.
/// The function does not allocate.
#[must_use]
pub fn turns_main_zone_on(line: &str) -> bool {
    let text = bytes(line);
    MAIN_ZONE_ON_STARTS
        .iter()
        .any(|start| after(text.clone(), start).is_some())
}

/// Returns true if a command line selects the source of the main zone: it
/// starts with `SI`, and the rest is not `?`.
///
/// A source select can turn the main zone on. ASCII white space and the case
/// of the letters do not count. A line with an unknown source or with no
/// source counts, also with a `?` after the source. The source selects of
/// zone 2 and zone 3 (`Z2`, `Z3`) do not count.
///
/// [`Command::selects_main_source`] gives the same answer for a typed
/// command. The function does not allocate.
#[must_use]
pub fn selects_main_source(line: &str) -> bool {
    after(bytes(line), b"SI").is_some_and(|rest| !rest.eq(*b"?"))
}

/// The commands that no check of this file names: each check answers
/// `false` for them. A new command goes here or gets an arm in each check.
macro_rules! no_speaker_rule {
    () => {
        Self::PowerStandby
            | Self::DevicePowerStandby
            | Self::VolumeUp
            | Self::VolumeDown
            | Self::SetVolume(_)
            | Self::Mute(_)
            | Self::SelectSoundMode(_)
            | Self::SoundModeNext
            | Self::SoundModePrevious
            | Self::AllZoneStereo(_)
            | Self::VideoSelectSource(_)
            | Self::VideoSelectLast
            | Self::RecordSource(_)
            | Self::RecordSourceOff
            | Self::Play
            | Self::Pause
            | Self::Stop
            | Self::NetworkAudio(_)
            | Self::CursorUp
            | Self::CursorDown
            | Self::CursorLeft
            | Self::CursorRight
            | Self::CursorEnter
            | Self::Back
            | Self::Info
            | Self::Options
            | Self::SetupMenu(_)
            | Self::InstaPrevue(_)
            | Self::SourceMenu(_)
            | Self::ToneControl(_)
            | Self::SetBass(_)
            | Self::BassUp
            | Self::BassDown
            | Self::SetTreble(_)
            | Self::TrebleUp
            | Self::TrebleDown
            | Self::DynamicEq(_)
            | Self::SetMultiEq(_)
            | Self::SetReferenceLevelOffset(_)
            | Self::SetDynamicVolume(_)
            | Self::Lfc(_)
            | Self::SetContainmentAmount(_)
            | Self::ContainmentAmountUp
            | Self::ContainmentAmountDown
            | Self::AutoLipSync(_)
            | Self::SetTrigger(..)
            | Self::SetInputMode(_)
            | Self::SetDeviceSetting(_)
            | Self::SetZoneSetting(_)
            | Self::Tuner(_)
            | Self::SetPictureSetting(_)
            | Self::SetVideoSetting(_)
            | Self::RemoteKey(_)
            | Self::DenonKeyCode(_)
            | Self::MarantzKeyCode(_)
    };
}

#[expect(
    clippy::unnested_or_patterns,
    reason = "`no_speaker_rule` gives a list of patterns"
)]
impl Command<'_> {
    /// Returns true if the command changes a speaker setting. The answer is
    /// the one that [`changes_speaker_setting`] gives for the line of the
    /// command, in each zone and for each brand. No text is written. A
    /// command that has no line, for example with a value out of range, is
    /// answered by its kind, and [`Command::Raw`] by its text.
    #[must_use]
    pub fn changes_speaker_setting(&self) -> bool {
        // Each command has an arm, so that a new command gets an answer.
        match *self {
            Self::SetChannelVolume(_) => true,
            Self::SetSoundSetting(value) => value.changes_speaker_setting(),
            Self::Raw(text) => changes_speaker_setting(text),
            Self::PowerOn
            | Self::DevicePowerOn
            | Self::SelectSource(_)
            | Self::SetDiracFilter(_)
            | no_speaker_rule!() => false,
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
            Self::SetChannelVolume(_)
            | Self::PowerOn
            | Self::DevicePowerOn
            | Self::SelectSource(_)
            | Self::SetDiracFilter(_)
            | no_speaker_rule!() => false,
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
            Self::SetChannelVolume(_)
            | Self::SetSoundSetting(_)
            | Self::PowerOn
            | Self::DevicePowerOn
            | Self::SelectSource(_)
            | no_speaker_rule!() => false,
        }
    }

    /// Returns true if the command turns the main zone on when it is sent to
    /// `zone`. The answer is the one that [`turns_main_zone_on`] gives for
    /// the line of the command. No text is written. [`Command::PowerOn`]
    /// counts for the main zone only, [`Command::DevicePowerOn`] for each
    /// zone, and [`Command::Raw`] by its text.
    #[must_use]
    pub fn turns_main_zone_on(&self, zone: Zone) -> bool {
        match *self {
            Self::PowerOn => zone == Zone::Main,
            Self::DevicePowerOn => true,
            Self::Raw(text) => turns_main_zone_on(text),
            Self::SetChannelVolume(_)
            | Self::SetSoundSetting(_)
            | Self::SelectSource(_)
            | Self::SetDiracFilter(_)
            | no_speaker_rule!() => false,
        }
    }

    /// Returns true if the command selects the source of the main zone when
    /// it is sent to `zone`. The answer is the one that
    /// [`selects_main_source`] gives for the line of the command. No text is
    /// written. [`Command::SelectSource`] counts for the main zone only, also
    /// with a source that has no line, but not with the text `?`.
    /// [`Command::Raw`] is answered by its text.
    #[must_use]
    pub fn selects_main_source(&self, zone: Zone) -> bool {
        match *self {
            Self::SelectSource(source) => {
                let query = source
                    .select_text()
                    .is_some_and(|text| bytes(text).eq(*b"?"));
                zone == Zone::Main && !query
            }
            Self::Raw(text) => selects_main_source(text),
            Self::SetChannelVolume(_)
            | Self::SetSoundSetting(_)
            | Self::PowerOn
            | Self::DevicePowerOn
            | Self::SetDiracFilter(_)
            | no_speaker_rule!() => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brand::Brand;
    use crate::channel::{ChannelLevel, ChannelVolumeCommand};
    use crate::device_settings::DeviceSettingValue;
    use crate::remote_key::RemoteKey;
    use crate::sound_settings::SoundStep;
    use crate::source::Source;
    use crate::telnet::Query;
    use crate::tone::ToneLevel;
    use crate::values::{
        DimmerMode, EffectSpeakerSelection, FrontSpeakers, SpeakerPreset, SurroundBackMode,
    };
    use crate::volume::Volume;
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
            "PSBSC 8?",
            "PSDIL 5?",
            "PSCLV 5?",
            "PSFH:1?",
            "PSSB:1?",
            "CVFL 5?",
            "CVC 5?",
            "CV1?",
            "CV 5?",
            "CVS2?",
            "CVSWX2?",
            "CVSW12?",
            "CVSW2X?",
            "PSSWL12?",
            "PSSWLX?",
            "CVC UP?",
            "cvc up ?",
            "CVUP?",
            "CVXX ?",
            "CVSWL ?",
            "CVSW2 2?",
            "PSSWL2 2?",
            "PSSWL 5?",
            "PSSWL1?",
            "PSSWL9?",
            "CVSW 0?",
            "CVSW1?",
            "CVSW5?",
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
            "CVSW?",
            "CVSW4?",
            "PSSWL4 ?",
            "PSSWL2?",
            "PSSWR ON?",
            "CV?\r",
            // White space does not count: these read like `PSSWL2 ?` and
            // `CVSW2 ?`.
            "PSSWL 2?",
            "CVSW 2?",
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

    #[test]
    fn lines_that_turn_the_main_zone_on() {
        for line in [
            "PWON", "ZMON", " zmon ", "pw on", "ZM ON", "Zm\tOn", "ZMON1", "PWON?", "ZMON ?",
        ] {
            assert!(turns_main_zone_on(line), "{line:?}");
        }
        for line in [
            "PWSTANDBY",
            "ZMOFF",
            "PW?",
            "ZM?",
            "PW ?",
            "Z2ON",
            "Z3ON",
            "z2 on",
            "Z2OFF",
            "PWO",
            "ZM",
            "ZMFAVORITE1",
            "ZMO FF",
            "XZMON",
            "SIZMON",
            "",
        ] {
            assert!(!turns_main_zone_on(line), "{line:?}");
        }
    }

    #[test]
    fn lines_that_select_the_main_source() {
        for line in [
            "SITV",
            " si tv ",
            "SISAT/CBL",
            "SI",
            "SITV?",
            "SI??",
            "si ?x",
        ] {
            assert!(selects_main_source(line), "{line:?}");
        }
        for line in [
            "SI?", " si ? ", "Z2TV", "Z3CD", "SVTV", "SRTV", "S", "MSSTEREO", "XSITV", "",
        ] {
            assert!(!selects_main_source(line), "{line:?}");
        }
    }

    #[test]
    fn a_query_of_each_channel_changes_no_speaker_setting() {
        let mut line = String::new();
        for channel in Channel::ALL {
            line.clear();
            line.push_str("CV");
            line.push_str(channel.code());
            line.push_str(" ?");
            assert!(!changes_speaker_setting(&line), "{line:?}");
        }
        for subwoofer in Subwoofer::ALL {
            line.clear();
            line.push_str("PS");
            line.push_str(subwoofer.code());
            line.push_str(" ?");
            assert!(!changes_speaker_setting(&line), "{line:?}");
        }
    }

    #[test]
    fn no_query_of_the_library_counts() {
        for query in Query::ALL {
            let mut found = false;
            for brand in [Brand::Denon, Brand::Marantz] {
                let Some(text) = query.text(brand) else {
                    continue;
                };
                found = true;
                assert!(!changes_speaker_setting(text), "{text:?}");
                assert!(!selects_speaker_preset(text), "{text:?}");
                assert!(!selects_dirac_slot(text), "{text:?}");
                assert!(!turns_main_zone_on(text), "{text:?}");
                assert!(!selects_main_source(text), "{text:?}");
            }
            // The query has a text for at least one brand.
            assert!(found, "{query:?}");
        }
    }

    /// Sound settings and steps: the ones that the questions tell apart, and
    /// others.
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

    /// Commands of each kind that the questions tell apart, and commands of
    /// other kinds.
    fn commands() -> Vec<Command<'static>> {
        let level = ChannelLevel::from_half_db(1).unwrap();
        let mut commands = sound_commands();
        commands.extend([
            Command::SetChannelVolume(ChannelVolumeCommand::ResetAll),
            Command::SetZoneSetting(ZoneSettingValue::BassUp),
            Command::SetZoneSetting(ZoneSettingValue::LeftLevel(1)),
            Command::SetZoneSetting(ZoneSettingValue::RightLevelUp),
            Command::PowerOn,
            Command::PowerStandby,
            Command::DevicePowerOn,
            Command::DevicePowerStandby,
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
            Command::Raw("pw on"),
            Command::Raw("ZMON"),
            Command::Raw("Z2ON"),
            Command::Raw("ZM?"),
            Command::Raw("si tv"),
            Command::Raw("SI?"),
            Command::Raw("Z2TV"),
            Command::SelectSource(&Source::Tv),
            Command::VideoSelectSource(&Source::Tv),
            Command::RecordSource(&Source::Tv),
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
                    assert_eq!(
                        command.turns_main_zone_on(zone),
                        turns_main_zone_on(&line),
                        "{command:?} {line:?}"
                    );
                    assert_eq!(
                        command.selects_main_source(zone),
                        selects_main_source(&line),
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
        assert!(Command::PowerOn.turns_main_zone_on(Zone::Main));
        assert!(!Command::PowerOn.turns_main_zone_on(Zone::Zone2));
        assert!(!Command::PowerOn.turns_main_zone_on(Zone::Zone3));
        assert!(Command::DevicePowerOn.turns_main_zone_on(Zone::Zone2));
        assert!(!Command::PowerStandby.turns_main_zone_on(Zone::Main));
        assert!(!Command::DevicePowerStandby.turns_main_zone_on(Zone::Main));
        assert!(!Command::PowerOn.changes_speaker_setting());
        let select = Command::SelectSource(&Source::Tv);
        assert!(select.selects_main_source(Zone::Main));
        assert!(!select.selects_main_source(Zone::Zone2));
        assert!(!select.selects_main_source(Zone::Zone3));
        assert!(!select.turns_main_zone_on(Zone::Main));
        // A source without a line is answered by its kind.
        assert!(Command::SelectSource(&Source::MainSource).selects_main_source(Zone::Main));
        assert!(!Command::VideoSelectSource(&Source::Tv).selects_main_source(Zone::Main));
        // The text `?` writes the query `SI?`.
        let mut line = String::new();
        for (text, selects) in [(" ?", false), ("XYZ", true)] {
            let source = Source::Other(text.into());
            let command = Command::SelectSource(&source);
            line.clear();
            command
                .write_line(Brand::Denon, Zone::Main, &mut line)
                .unwrap();
            assert_eq!(command.selects_main_source(Zone::Main), selects, "{line:?}");
            assert_eq!(selects_main_source(&line), selects, "{line:?}");
        }
    }
}
