//! Sound settings that the receiver reports on telnet as `PS` events.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::error::{Argument, Error};
use crate::shared::{insert_text, keep_or_set, number, on_off, on_off_code, put, set};
use crate::{
    AudioRestorer, AudysseyDsx, Auro3dMode, AuroMatic3dPreset, ChannelLevel, DacFilter,
    DialogEnhancerLevel, Drc, DynamicCompression, EffectSpeakerSelection, FrontSpeakers, ImaxAudio,
    ImaxMode, ImaxSubwooferOutput, Mdax, PliizHeightGain, ProLogicMode, RoomSize, SpeakerPreset,
    SurroundBackMode, SurroundLevelCompensation,
};

/// The name that a receiver uses for the center width: `PSCEN` in the protocol
/// specs, `PSCEW` on some current receivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CenterWidthName {
    /// `PSCEN`.
    Cen,
    /// `PSCEW`.
    Cew,
}

/// Query for the balance. Few receivers have a balance, so it is not in the
/// state queries.
pub const BALANCE_QUERY: &str = "BL?";

/// Query for the LFE level of a 7.1 channel input. Receivers answer it only
/// with a 7.1 channel input, so it is not in the state queries.
pub const LFE_EXTERNAL_INPUT_QUERY: &str = "PSLFL ?";

/// Highest value of each number, as the widest spec allows it. A receiver
/// can list a smaller range in its device information.
pub(crate) const MAX_AURO_STRENGTH: u16 = 16;
pub(crate) const MAX_BASS_SYNC: u16 = 16;
pub(crate) const MAX_LFE_LEVEL: u16 = 10;
pub(crate) const MAX_DIALOG_CONTROL: u16 = 6;
pub(crate) const MAX_DELAY_TIME: u16 = 300;
pub(crate) const MAX_AUDIO_DELAY: u16 = 500;
const MAX_DIMENSION: u16 = 6;
const MAX_CENTER_WIDTH: u16 = 7;
pub(crate) const MAX_EFFECT_LEVEL: u16 = 15;
/// Highest balance step to the left and to the right.
const MAX_BALANCE: i8 = 12;
/// Values of the LFE level of a 7.1 channel input in dB.
const LFE_EXTERNAL_INPUT_DB: [u16; 4] = [0, 5, 10, 15];
/// Highest dialog level in dB, above and below 0 dB.
const MAX_DIALOG_LEVEL_DB: i8 = 12;
/// Highest stage width and stage height in dB, above and below 0 dB.
const MAX_STAGE_DB: i8 = 10;
/// Center image and center gain go from 0.0 to 1.0 in steps of 0.1.
const MAX_TENTHS: u16 = 10;
/// Values of the IMAX filters in Hz.
const IMAX_HIGH_PASS_HZ: [u16; 12] = [40, 60, 70, 80, 90, 100, 110, 120, 150, 180, 200, 250];
const TACTILE_LOW_PASS_HZ: [u16; 11] = [40, 60, 80, 90, 100, 110, 120, 150, 180, 200, 250];
const IMAX_LOW_PASS_HZ: [u16; 10] = [70, 80, 90, 100, 110, 120, 150, 180, 200, 250];

/// Most `other` entries that are kept. A faulty receiver cannot make the
/// table grow past it.
const MAX_OTHER: usize = 256;

/// The sound settings of a receiver. A value is `None` until the receiver
/// reports it. A setting that has a name or a value that this library does not
/// know is kept as text in [`other`](Self::other).
///
/// A known name with a value that is not known keeps its typed value, so that
/// value can be older than the text for the same name in `other`.
///
/// Which receivers have a setting: see the variant of [`SoundSettingValue`]
/// with the same name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundSettings {
    /// Audio restorer.
    pub audio_restorer: Option<AudioRestorer>,
    /// Room size.
    pub room_size: Option<RoomSize>,
    /// Surround level compensation.
    pub surround_level: Option<SurroundLevelCompensation>,
    /// Dimension, from 0 to 6.
    pub dimension: Option<u8>,
    /// Center width, from 0 to 7.
    pub center_width: Option<u8>,
    /// The name that the receiver used for the center width.
    pub center_width_name: Option<CenterWidthName>,
    /// Dialog enhancer.
    pub dialog_enhancer: Option<DialogEnhancerLevel>,
    /// Dynamic range compression.
    pub drc: Option<Drc>,
    /// Auro-3D mode.
    pub auro_3d_mode: Option<Auro3dMode>,
    /// Auro-Matic preset.
    pub auro_matic_preset: Option<AuroMatic3dPreset>,
    /// Auro-Matic strength, from 0 to 16.
    pub auro_matic_strength: Option<u8>,
    /// Speakers used for the effect channels.
    pub effect_speakers: Option<EffectSpeakerSelection>,
    /// MDAX level.
    pub mdax: Option<Mdax>,
    /// The receiver reported MDAX medium as `MED`, not `MID`. Applying a
    /// command with `MED` sets it too. It stays set.
    pub mdax_medium_med: bool,
    /// DAC filter.
    pub dac_filter: Option<DacFilter>,
    /// IMAX mode.
    pub imax: Option<ImaxMode>,
    /// IMAX audio settings.
    pub imax_audio: Option<ImaxAudio>,
    /// IMAX subwoofer output.
    pub imax_subwoofer_output: Option<ImaxSubwooferOutput>,
    /// IMAX subwoofer mode is on.
    pub imax_subwoofer_mode: Option<bool>,
    /// IMAX high pass filter in Hz.
    pub imax_high_pass: Option<u16>,
    /// IMAX low pass filter in Hz.
    pub imax_low_pass: Option<u16>,
    /// The subwoofer is on.
    pub subwoofer: Option<bool>,
    /// The receiver reported the subwoofer with `CVSW ON` or `CVSW OFF`, as
    /// some stereo receivers do, not with `PSSWR`. It stays set.
    pub subwoofer_cv: bool,
    /// Subwoofer level adjust is on: the subwoofer levels apply.
    pub subwoofer_level_adjust: Option<bool>,
    /// Level of subwoofer 1 to 4. The first is subwoofer 1.
    pub subwoofer_levels: [Option<ChannelLevel>; 4],
    /// LFE level, as dB below 0 dB, from 0 to 10.
    pub lfe_level: Option<u8>,
    /// LFE level of a 7.1 channel input in dB: 0, 5, 10 or 15.
    pub lfe_external_input: Option<u8>,
    /// Balance, from -12 (left) to +12 (right).
    pub balance: Option<i8>,
    /// Level of the center speaker.
    pub center_level: Option<ChannelLevel>,
    /// Neural:X is on.
    pub neural_x: Option<bool>,
    /// Panorama is on.
    pub panorama: Option<bool>,
    /// Center spread is on.
    pub center_spread: Option<bool>,
    /// Loudness management is on.
    pub loudness_management: Option<bool>,
    /// Speaker virtualizer is on.
    pub speaker_virtualizer: Option<bool>,
    /// Graphic EQ is on.
    pub graphic_eq: Option<bool>,
    /// Headphone EQ is on.
    pub headphone_eq: Option<bool>,
    /// Cinema EQ is on.
    pub cinema_eq: Option<bool>,
    /// Bass sync in steps, from 0 to 16.
    pub bass_sync: Option<u8>,
    /// Dialog control in dB, from 0 to 6.
    pub dialog_control: Option<u8>,
    /// Delay time in ms, from 0 to 300.
    pub delay_time: Option<u16>,
    /// Audio delay in ms, from 0 to 500. Receivers from before about 2016
    /// take 0 to 200.
    pub audio_delay: Option<u16>,
    /// Front speaker output.
    pub front_speakers: Option<FrontSpeakers>,
    /// The effect is on.
    pub effect: Option<bool>,
    /// Effect level. The setter takes 1 to 15. A reported 0 is kept.
    pub effect_level: Option<u8>,
    /// Center image in tenths, from 0 to 10 (0.0 to 1.0).
    pub center_image: Option<u8>,
    /// Center gain in tenths, from 0 to 10 (0.0 to 1.0).
    pub center_gain: Option<u8>,
    /// The tactile transducer is on.
    pub tactile_transducer: Option<bool>,
    /// Level of the tactile transducer.
    pub tactile_level: Option<ChannelLevel>,
    /// Low pass filter of the tactile transducer in Hz.
    pub tactile_low_pass: Option<u16>,
    /// The channel of the tactile transducer is on (`CVTTR`). It is not the
    /// same switch as [`SoundSettings::tactile_transducer`].
    pub tactile_channel: Option<bool>,
    /// Channel level of the tactile transducer (`CVTTR`). It is not the same
    /// value as [`SoundSettings::tactile_level`].
    pub tactile_channel_level: Option<ChannelLevel>,
    /// The front height output is on.
    pub front_height: Option<bool>,
    /// Mode of Dolby `PLII`, `PLIIx`, `PLIIz` and DTS Neo.
    pub pro_logic_mode: Option<ProLogicMode>,
    /// Mode of the surround back speakers.
    pub surround_back_mode: Option<SurroundBackMode>,
    /// Dynamic compression (D.COMP).
    pub dynamic_compression: Option<DynamicCompression>,
    /// Auto flag detect mode (AFDM) is on.
    pub auto_flag_detect: Option<bool>,
    /// Dialog Level Adjust is on.
    pub dialog_level_adjust: Option<bool>,
    /// Dialog level in dB, from -12 to 12.
    pub dialog_level: Option<i8>,
    /// Audyssey DSX.
    pub audyssey_dsx: Option<AudysseyDsx>,
    /// Stage width of Audyssey DSX in dB, from -10 to 10.
    pub stage_width: Option<i8>,
    /// Stage height of Audyssey DSX in dB, from -10 to 10.
    pub stage_height: Option<i8>,
    /// Height gain of Dolby `PLIIz`.
    pub height_gain: Option<PliizHeightGain>,
    /// Settings that have a name or a value that this library does not know.
    /// The key is the name without `PS`, or without `SS` for the tactile
    /// transducer (`SSTTR`). The value is the text that follows it. A known
    /// value of a name removes its entry. For a name that has an
    /// on/off value and a number (`EFF`, `SWL`, `DIL`), only a known number
    /// removes it.
    pub other: BTreeMap<String, String>,
}

/// Names that have an on/off value and a number: the names whose arm in
/// `apply_known` or `apply_older` reads `on_off` first and a number
/// otherwise. A new arm of that form needs its name here.
const ON_OFF_AND_NUMBER: [&str; 3] = ["EFF", "SWL", "DIL"];

impl SoundSettings {
    /// Applies a `PS` event or an `SSTTR` event. `name` is the name without
    /// `PS` or `SS`, for example `RSTR` or `TTRLEV`, and `value` is the text
    /// that follows it. Returns true if something changed. Events that the
    /// state keeps in other values, such as the tone control, do not come
    /// here.
    pub(crate) fn apply(&mut self, name: &str, value: &str) -> bool {
        let value = value.trim();
        match self.apply_known(name, value) {
            // A known value replaces a text that was kept for the name. For a
            // name with an on/off value and a number, only a known number
            // replaces it.
            Some(changed) => {
                let keeps = ON_OFF_AND_NUMBER.contains(&name) && on_off(value).is_some();
                changed | (!keeps && self.other.remove(name).is_some())
            }
            None => self.apply_other(name, value),
        }
    }

    /// Applies the text of a `BL` event without `BL`, for example `L01`, `0`
    /// or `R12`. Returns true if the balance changed.
    pub(crate) fn apply_balance(&mut self, value: &str) -> bool {
        keep_or_set(&mut self.balance, balance_answer(value.trim()))
    }

    /// Applies the text of a `CVTTR` event without `CVTTR`, for example `ON`
    /// or `50`. Returns true if the state changed.
    pub(crate) fn apply_tactile_channel(&mut self, value: &str) -> bool {
        let value = value.trim();
        match on_off(value) {
            Some(on) => put(&mut self.tactile_channel, Some(on)),
            None => put(
                &mut self.tactile_channel_level,
                ChannelLevel::from_code(value),
            ),
        }
        .unwrap_or(false)
    }

    /// Reads the center width and remembers the name that the receiver used.
    fn apply_center_width(&mut self, name: CenterWidthName, value: &str) -> Option<bool> {
        let width = put(&mut self.center_width, number(value, MAX_CENTER_WIDTH))?;
        let renamed = put(&mut self.center_width_name, Some(name))?;
        Some(width || renamed)
    }

    /// Applies `CVSW ON` or `CVSW OFF`: the subwoofer on or off. Returns true
    /// if the value or the form changed.
    pub(crate) fn apply_subwoofer_cv(&mut self, on: bool) -> bool {
        let changed = set(&mut self.subwoofer, Some(on));
        let new_form = !self.subwoofer_cv;
        self.subwoofer_cv = true;
        changed || new_form
    }

    /// The command value that turns the subwoofer on or off: `CVSW` once the
    /// receiver has reported it, else `PSSWR`.
    #[must_use]
    pub const fn subwoofer_value(&self, on: bool) -> SoundSettingValue {
        if self.subwoofer_cv {
            SoundSettingValue::SubwooferCv(on)
        } else {
            SoundSettingValue::Subwoofer(on)
        }
    }

    /// The command value that sets the MDAX level. For medium: `MED` once the
    /// receiver has reported it, else `MID`.
    #[must_use]
    pub const fn mdax_value(&self, level: Mdax) -> SoundSettingValue {
        if self.mdax_medium_med && matches!(level, Mdax::Medium) {
            SoundSettingValue::MdaxMediumMed
        } else {
            SoundSettingValue::Mdax(level)
        }
    }

    /// Reads the MDAX level. Some receivers write medium as `MED`.
    fn apply_mdax(&mut self, value: &str) -> Option<bool> {
        let med = value == "MED";
        let level = if med {
            Some(Mdax::Medium)
        } else {
            Mdax::from_code(value)
        };
        let changed = put(&mut self.mdax, level)?;
        let new_form = med && !self.mdax_medium_med;
        self.mdax_medium_med |= med;
        Some(changed || new_form)
    }

    /// `None` if the name or the value is not known.
    fn apply_known(&mut self, name: &str, value: &str) -> Option<bool> {
        match name {
            "RSTR" => put(&mut self.audio_restorer, AudioRestorer::from_code(value)),
            "RSZ" => put(&mut self.room_size, RoomSize::from_code(value)),
            "SURLEV" => put(
                &mut self.surround_level,
                SurroundLevelCompensation::from_code(value),
            ),
            "DIM" => put(&mut self.dimension, number(value, MAX_DIMENSION)),
            "CEN" => self.apply_center_width(CenterWidthName::Cen, value),
            "CEW" => self.apply_center_width(CenterWidthName::Cew, value),
            "DEH" => put(
                &mut self.dialog_enhancer,
                DialogEnhancerLevel::from_code(value),
            ),
            "DRC" => put(&mut self.drc, Drc::from_code(value)),
            "AUROMODE" => put(&mut self.auro_3d_mode, Auro3dMode::from_code(value)),
            "AUROPR" => put(
                &mut self.auro_matic_preset,
                AuroMatic3dPreset::from_code(value),
            ),
            "AUROST" => put(
                &mut self.auro_matic_strength,
                number(value, MAX_AURO_STRENGTH),
            ),
            "SP:" => put(
                &mut self.effect_speakers,
                EffectSpeakerSelection::from_code(value),
            ),
            "MDAX" => self.apply_mdax(value),
            "DACFIL" => put(&mut self.dac_filter, DacFilter::from_code(value)),
            "IMAX" => put(&mut self.imax, ImaxMode::from_code(value)),
            "IMAXAUD" => put(&mut self.imax_audio, ImaxAudio::from_code(value)),
            "IMAXSWO" => put(
                &mut self.imax_subwoofer_output,
                ImaxSubwooferOutput::from_code(value),
            ),
            "IMAXSWM" => put(&mut self.imax_subwoofer_mode, on_off(value)),
            "IMAXHPF" => put(&mut self.imax_high_pass, number(value, 999)),
            "IMAXLPF" => put(&mut self.imax_low_pass, number(value, 999)),
            "SWR" => put(&mut self.subwoofer, on_off(value)),
            "SWL" => match on_off(value) {
                Some(on) => put(&mut self.subwoofer_level_adjust, Some(on)),
                None => put(
                    &mut self.subwoofer_levels[0],
                    ChannelLevel::from_code(value),
                ),
            },
            "SWL2" => put(
                &mut self.subwoofer_levels[1],
                ChannelLevel::from_code(value),
            ),
            "SWL3" => put(
                &mut self.subwoofer_levels[2],
                ChannelLevel::from_code(value),
            ),
            "SWL4" => put(
                &mut self.subwoofer_levels[3],
                ChannelLevel::from_code(value),
            ),
            "LFE" => put(&mut self.lfe_level, number(value, MAX_LFE_LEVEL)),
            "LFL" => put(
                &mut self.lfe_external_input,
                number(value, 15).filter(|db: &u8| LFE_EXTERNAL_INPUT_DB.contains(&u16::from(*db))),
            ),
            "CLV" => put(&mut self.center_level, ChannelLevel::from_code(value)),
            "NEURAL" => put(&mut self.neural_x, on_off(value)),
            "PAN" => put(&mut self.panorama, on_off(value)),
            "CES" => put(&mut self.center_spread, on_off(value)),
            "LOM" => put(&mut self.loudness_management, on_off(value)),
            "SPV" => put(&mut self.speaker_virtualizer, on_off(value)),
            "GEQ" => put(&mut self.graphic_eq, on_off(value)),
            "HEQ" => put(&mut self.headphone_eq, on_off(value)),
            // The event is `PSCINEMA EQ.ON`, so the name ends at the space.
            "CINEMA" => put(&mut self.cinema_eq, on_off(value.strip_prefix("EQ.")?)),
            "BSC" => put(&mut self.bass_sync, number(value, MAX_BASS_SYNC)),
            "DIC" => put(&mut self.dialog_control, number(value, MAX_DIALOG_CONTROL)),
            "DEL" => put(&mut self.delay_time, number(value, MAX_DELAY_TIME)),
            "DELAY" => put(&mut self.audio_delay, number(value, MAX_AUDIO_DELAY)),
            "FRONT" => put(&mut self.front_speakers, FrontSpeakers::from_code(value)),
            "EFF" => match on_off(value) {
                Some(on) => put(&mut self.effect, Some(on)),
                None => put(&mut self.effect_level, number(value, MAX_EFFECT_LEVEL)),
            },
            "CEI" => put(&mut self.center_image, number(value, MAX_TENTHS)),
            "CEG" => put(&mut self.center_gain, number(value, MAX_TENTHS)),
            "TTR" => put(&mut self.tactile_transducer, on_off(value)),
            "TTRLEV" => put(&mut self.tactile_level, ChannelLevel::from_code(value)),
            "TTRLPF" => put(&mut self.tactile_low_pass, number(value, 999)),
            _ => self.apply_older(name, value),
        }
    }

    /// Settings of older receivers, and Dialog Level Adjust. `None` if
    /// the name or the value is not known.
    fn apply_older(&mut self, name: &str, value: &str) -> Option<bool> {
        match name {
            "FH" => put(&mut self.front_height, on_off(value)),
            "MODE" => put(&mut self.pro_logic_mode, ProLogicMode::from_code(value)),
            "SB" => put(
                &mut self.surround_back_mode,
                SurroundBackMode::from_code(value),
            ),
            "DCO" => put(
                &mut self.dynamic_compression,
                DynamicCompression::from_code(value),
            ),
            "AFD" => put(&mut self.auto_flag_detect, on_off(value)),
            "DIL" => match on_off(value) {
                Some(on) => put(&mut self.dialog_level_adjust, Some(on)),
                None => put(
                    &mut self.dialog_level,
                    decibels_answer(value, MAX_DIALOG_LEVEL_DB),
                ),
            },
            "DSX" => put(&mut self.audyssey_dsx, AudysseyDsx::from_code(value)),
            "STW" => put(&mut self.stage_width, decibels_answer(value, MAX_STAGE_DB)),
            "STH" => put(&mut self.stage_height, decibels_answer(value, MAX_STAGE_DB)),
            "PHG" => put(&mut self.height_gain, PliizHeightGain::from_code(value)),
            _ => None,
        }
    }

    /// Keeps the text of a setting that is not known. Names that are not
    /// short letters and digits, empty values, queries and the steps `UP` and
    /// `DOWN` are ignored.
    fn apply_other(&mut self, name: &str, value: &str) -> bool {
        let valid = (1..=16).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric())
            && !value.is_empty()
            && !matches!(value, "?" | "UP" | "DOWN");
        if !valid {
            return false;
        }
        insert_text(&mut self.other, name, value, MAX_OTHER)
    }
}

/// A sound setting to send to the receiver. The text depends on the setting.
/// A number outside the range that the receiver accepts is an error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SoundSettingValue {
    /// Audio restorer. Denon receivers only.
    AudioRestorer(AudioRestorer),
    /// Room size. Denon receivers only.
    RoomSize(RoomSize),
    /// Surround level compensation.
    SurroundLevel(SurroundLevelCompensation),
    /// Dialog enhancer.
    DialogEnhancer(DialogEnhancerLevel),
    /// Dynamic range compression.
    Drc(Drc),
    /// Auro-3D mode.
    Auro3dMode(Auro3dMode),
    /// Auro-Matic preset.
    AuroMaticPreset(AuroMatic3dPreset),
    /// Auro-Matic strength, from 0 to 16. Some receivers take 0 to 15, others
    /// 1 to 16.
    AuroMaticStrength(u8),
    /// Speakers used for the effect channels.
    EffectSpeakers(EffectSpeakerSelection),
    /// MDAX level. Marantz receivers only. For medium, see
    /// [`SoundSettings::mdax_value`].
    Mdax(Mdax),
    /// MDAX medium, sent as `PSMDAX MED`. Some Marantz receivers use this
    /// text, see [`SoundSettings::mdax_value`].
    MdaxMediumMed,
    /// DAC filter. Marantz receivers only.
    DacFilter(DacFilter),
    /// IMAX mode.
    Imax(ImaxMode),
    /// IMAX audio settings.
    ImaxAudio(ImaxAudio),
    /// IMAX subwoofer output.
    ImaxSubwooferOutput(ImaxSubwooferOutput),
    /// IMAX subwoofer mode.
    ImaxSubwooferMode(bool),
    /// IMAX high pass filter in Hz: 40, 60, 70, 80, 90, 100, 110, 120, 150,
    /// 180, 200 or 250.
    ImaxHighPass(u16),
    /// IMAX low pass filter in Hz: 70, 80, 90, 100, 110, 120, 150, 180, 200
    /// or 250.
    ImaxLowPass(u16),
    /// Subwoofer on or off, with `PSSWR`.
    Subwoofer(bool),
    /// Subwoofer on or off, with `CVSW`. Some stereo receivers use this
    /// form, see [`SoundSettings::subwoofer_value`].
    SubwooferCv(bool),
    /// Subwoofer level adjust on or off. The subwoofer levels apply only when
    /// it is on. Receivers of about 2014 to 2017 only.
    SubwooferLevelAdjust(bool),
    /// Level of a subwoofer. `number` is 1 to 4.
    SubwooferLevel {
        /// Subwoofer number, from 1 to 4.
        number: u8,
        /// The level.
        level: ChannelLevel,
    },
    /// LFE level, as dB below 0 dB, from 0 to 10.
    LfeLevel(u8),
    /// Level of the center speaker. Some receivers with HEOS only.
    CenterLevel(ChannelLevel),
    /// Center spread.
    CenterSpread(bool),
    /// Center width, from 0 to 7, with the name `PSCEN` of the protocol specs.
    CenterWidth(u8),
    /// Center width, from 0 to 7, with the name `PSCEW` of some current
    /// receivers.
    CenterWidthCew(u8),
    /// Front speaker output. The receiver needs "Amp assign = Front B" in its
    /// setup.
    FrontSpeakers(FrontSpeakers),
    /// Speaker preset.
    SpeakerPreset(SpeakerPreset),
    /// Tactile transducer on (`true`) or off (`false`).
    TactileTransducer(bool),
    /// Raises the level of the tactile transducer by one step.
    TactileLevelUp,
    /// Lowers the level of the tactile transducer by one step.
    TactileLevelDown,
    /// Low pass filter of the tactile transducer in Hz: 40, 60, 80, 90, 100,
    /// 110, 120, 150, 180, 200 or 250.
    TactileLowPass(u16),
    /// Channel of the tactile transducer on (`true`) or off (`false`)
    /// (`CVTTR`). It is not the same switch as
    /// [`SoundSettingValue::TactileTransducer`]. The receiver ignores the
    /// `CVTTR` commands while that one is off.
    TactileChannel(bool),
    /// Channel level of the tactile transducer, from -12 to +12 dB
    /// (`CVTTR`). It is not the same value as the level of `SSTTRLEV`. The
    /// receiver ignores it while the channel is off.
    TactileChannelLevel(ChannelLevel),
    /// Raises the channel level of the tactile transducer by 0.5 dB.
    TactileChannelUp,
    /// Lowers the channel level of the tactile transducer by 0.5 dB.
    TactileChannelDown,
    /// LFE level of a 7.1 channel input in dB: 0, 5, 10 or 15.
    LfeExternalInput(u8),
    /// Balance, from -12 (left) to +12 (right). Few receivers have it.
    Balance(i8),
    /// Moves the balance one step to the left.
    BalanceLeft,
    /// Moves the balance one step to the right.
    BalanceRight,
    /// Effect on (`true`) or off (`false`). Older Denon receivers only.
    Effect(bool),
    /// Effect level, from 1 to 15. Denon receivers only.
    EffectLevel(u8),
    /// Center image in tenths, from 0 to 10 (0.0 to 1.0).
    CenterImage(u8),
    /// Center gain in tenths, from 0 to 10 (0.0 to 1.0). Older
    /// receivers only.
    CenterGain(u8),
    /// Raises a setting by one step of the receiver.
    StepUp(SoundStep),
    /// Lowers a setting by one step of the receiver.
    StepDown(SoundStep),
    /// Loudness management.
    LoudnessManagement(bool),
    /// Speaker virtualizer.
    SpeakerVirtualizer(bool),
    /// Graphic EQ.
    GraphicEq(bool),
    /// Headphone EQ.
    HeadphoneEq(bool),
    /// Cinema EQ.
    CinemaEq(bool),
    /// Neural:X.
    NeuralX(bool),
    /// Panorama.
    Panorama(bool),
    /// Dimension, from 0 to 6.
    Dimension(u8),
    /// Bass sync, from 0 to 16.
    BassSync(u8),
    /// Dialog control in dB, from 0 to 6.
    DialogControl(u8),
    /// Delay time in ms: 0 to 60 in steps of 3, then 70 to 300 in steps of
    /// 10. Denon receivers only.
    DelayTime(u16),
    /// Audio delay in ms, from 0 to 500. Receivers from before about 2016
    /// take 0 to 200.
    AudioDelay(u16),
    /// Dialog Level Adjust on (`true`) or off (`false`). Receivers of about
    /// 2014 to 2017 only.
    DialogLevelAdjust(bool),
    /// Dialog level in dB, from -12 to +12. Receivers of about 2014 to 2017
    /// only.
    DialogLevel(i8),
    /// Audyssey DSX. Older receivers only.
    AudysseyDsx(AudysseyDsx),
    /// Stage width of Audyssey DSX in dB, from -10 to +10. Older receivers
    /// only.
    StageWidth(i8),
    /// Stage height of Audyssey DSX in dB, from -10 to +10. Older receivers
    /// only.
    StageHeight(i8),
    /// Height gain of Dolby `PLIIz`. Older receivers only.
    HeightGain(PliizHeightGain),
    /// Mode of Dolby `PLII`, `PLIIx`, `PLIIz` and DTS Neo. Older receivers only.
    ProLogicMode(ProLogicMode),
    /// Mode of the surround back speakers. Older receivers only.
    SurroundBackMode(SurroundBackMode),
    /// Front height output on (`true`) or off (`false`). Older receivers
    /// only.
    FrontHeight(bool),
    /// Dynamic compression (D.COMP). Older receivers only.
    DynamicCompression(DynamicCompression),
    /// Auto flag detect mode (AFDM) on (`true`) or off (`false`). Older
    /// receivers only.
    AutoFlagDetect(bool),
}

impl SoundSettingValue {
    /// Tells if the command changes a speaker setting, as
    /// [`changes_speaker_setting`](crate::telnet::changes_speaker_setting)
    /// tells for its text. Each setting has an arm, so that a new setting
    /// gets an answer.
    pub(crate) const fn changes_speaker_setting(self) -> bool {
        match self {
            Self::Subwoofer(on) | Self::SubwooferCv(on) => !on,
            Self::SubwooferLevelAdjust(_)
            | Self::SubwooferLevel { .. }
            | Self::CenterLevel(_)
            | Self::BassSync(_)
            | Self::DialogLevelAdjust(_)
            | Self::DialogLevel(_)
            | Self::SurroundBackMode(_)
            | Self::FrontHeight(_) => true,
            Self::StepUp(step) | Self::StepDown(step) => match step {
                SoundStep::CenterLevel
                | SoundStep::SubwooferLevel(_)
                | SoundStep::BassSync
                | SoundStep::DialogLevel => true,
                SoundStep::AudioDelay
                | SoundStep::DelayTime
                | SoundStep::DialogControl
                | SoundStep::Dimension
                | SoundStep::CenterWidth
                | SoundStep::CenterWidthCew
                | SoundStep::LfeLevel
                | SoundStep::AuroMaticStrength
                | SoundStep::EffectLevel
                | SoundStep::CenterImage
                | SoundStep::CenterGain
                | SoundStep::StageWidth
                | SoundStep::StageHeight => false,
            },
            Self::AudioRestorer(_)
            | Self::RoomSize(_)
            | Self::SurroundLevel(_)
            | Self::DialogEnhancer(_)
            | Self::Drc(_)
            | Self::Auro3dMode(_)
            | Self::AuroMaticPreset(_)
            | Self::AuroMaticStrength(_)
            | Self::EffectSpeakers(_)
            | Self::Mdax(_)
            | Self::MdaxMediumMed
            | Self::DacFilter(_)
            | Self::Imax(_)
            | Self::ImaxAudio(_)
            | Self::ImaxSubwooferOutput(_)
            | Self::ImaxSubwooferMode(_)
            | Self::ImaxHighPass(_)
            | Self::ImaxLowPass(_)
            | Self::LfeLevel(_)
            | Self::CenterSpread(_)
            | Self::CenterWidth(_)
            | Self::CenterWidthCew(_)
            | Self::FrontSpeakers(_)
            | Self::SpeakerPreset(_)
            | Self::TactileTransducer(_)
            | Self::TactileLevelUp
            | Self::TactileLevelDown
            | Self::TactileLowPass(_)
            | Self::TactileChannel(_)
            | Self::TactileChannelLevel(_)
            | Self::TactileChannelUp
            | Self::TactileChannelDown
            | Self::LfeExternalInput(_)
            | Self::Balance(_)
            | Self::BalanceLeft
            | Self::BalanceRight
            | Self::Effect(_)
            | Self::EffectLevel(_)
            | Self::CenterImage(_)
            | Self::CenterGain(_)
            | Self::LoudnessManagement(_)
            | Self::SpeakerVirtualizer(_)
            | Self::GraphicEq(_)
            | Self::HeadphoneEq(_)
            | Self::CinemaEq(_)
            | Self::NeuralX(_)
            | Self::Panorama(_)
            | Self::Dimension(_)
            | Self::DialogControl(_)
            | Self::DelayTime(_)
            | Self::AudioDelay(_)
            | Self::AudysseyDsx(_)
            | Self::StageWidth(_)
            | Self::StageHeight(_)
            | Self::HeightGain(_)
            | Self::ProLogicMode(_)
            | Self::DynamicCompression(_)
            | Self::AutoFlagDetect(_) => false,
        }
    }

    /// Appends the command, without the line end, to `out`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::ValueOutOfRange`] for a number that the receiver does
    /// not accept. `out` is not changed then.
    pub(crate) fn write(self, out: &mut String) -> Result<(), Error> {
        let start = out.len();
        let result = self.write_text(out);
        if result.is_err() {
            out.truncate(start);
        }
        result
    }

    #[allow(clippy::too_many_lines, reason = "one arm for each setting")]
    fn write_text(self, out: &mut String) -> Result<(), Error> {
        match self {
            Self::AudioRestorer(v) => code(out, "PSRSTR ", v.code()),
            Self::RoomSize(v) => code(out, "PSRSZ ", v.code()),
            Self::SurroundLevel(v) => code(out, "PSSURLEV ", v.code()),
            Self::DialogEnhancer(v) => code(out, "PSDEH ", v.code()),
            Self::Drc(v) => code(out, "PSDRC ", v.code()),
            Self::Auro3dMode(v) => code(out, "PSAUROMODE ", v.code()),
            Self::AuroMaticPreset(v) => code(out, "PSAUROPR ", v.code()),
            Self::AuroMaticStrength(v) => digits(
                out,
                "PSAUROST ",
                Argument::AuroMaticStrength,
                u16::from(v),
                MAX_AURO_STRENGTH,
                2,
            ),
            Self::EffectSpeakers(v) => code(out, "PSSP:", v.code()),
            Self::Mdax(v) => code(out, "PSMDAX ", v.code()),
            Self::MdaxMediumMed => code(out, "PSMDAX ", "MED"),
            Self::DacFilter(v) => code(out, "PSDACFIL ", v.code()),
            Self::Imax(v) => code(out, "PSIMAX ", v.code()),
            Self::ImaxAudio(v) => code(out, "PSIMAXAUD ", v.code()),
            Self::ImaxSubwooferOutput(v) => code(out, "PSIMAXSWO ", v.code()),
            Self::ImaxSubwooferMode(on) => code(out, "PSIMAXSWM ", on_off_code(on)),
            Self::ImaxHighPass(hz) => hertz(
                out,
                "PSIMAXHPF ",
                Argument::ImaxHighPass,
                hz,
                &IMAX_HIGH_PASS_HZ,
            ),
            Self::ImaxLowPass(hz) => hertz(
                out,
                "PSIMAXLPF ",
                Argument::ImaxLowPass,
                hz,
                &IMAX_LOW_PASS_HZ,
            ),
            Self::Subwoofer(on) => code(out, "PSSWR ", on_off_code(on)),
            Self::SubwooferCv(on) => code(out, "CVSW ", on_off_code(on)),
            Self::SubwooferLevelAdjust(on) => code(out, "PSSWL ", on_off_code(on)),
            Self::SubwooferLevel { number, level } => {
                let name = match number {
                    1 => "PSSWL ",
                    2 => "PSSWL2 ",
                    3 => "PSSWL3 ",
                    4 => "PSSWL4 ",
                    _ => {
                        return Err(Error::ValueOutOfRange {
                            what: Argument::SubwooferNumber,
                        });
                    }
                };
                code(out, name, level.code())
            }
            Self::FrontSpeakers(v) => code(out, "PSFRONT ", v.code()),
            Self::Panorama(on) => code(out, "PSPAN ", on_off_code(on)),
            Self::SpeakerPreset(v) => code(out, "SPPR ", v.code()),
            Self::TactileTransducer(on) => code(out, "SSTTR ", on_off_code(on)),
            Self::TactileLevelUp => code(out, "SSTTRLEV ", "UP"),
            Self::TactileLevelDown => code(out, "SSTTRLEV ", "DOWN"),
            Self::TactileLowPass(hz) => hertz(
                out,
                "SSTTRLPF ",
                Argument::TactileLowPass,
                hz,
                &TACTILE_LOW_PASS_HZ,
            ),
            Self::TactileChannel(on) => code(out, "CVTTR ", on_off_code(on)),
            Self::TactileChannelLevel(level) => code(out, "CVTTR ", level.code()),
            Self::TactileChannelUp => code(out, "CVTTR ", "UP"),
            Self::TactileChannelDown => code(out, "CVTTR ", "DOWN"),
            Self::LfeExternalInput(db) => {
                if !LFE_EXTERNAL_INPUT_DB.contains(&u16::from(db)) {
                    return Err(Error::ValueOutOfRange {
                        what: Argument::LfeExternalInput,
                    });
                }
                digits(
                    out,
                    "PSLFL ",
                    Argument::LfeExternalInput,
                    u16::from(db),
                    15,
                    2,
                )
            }
            Self::Balance(step) => {
                if step.unsigned_abs() > MAX_BALANCE.unsigned_abs() {
                    return Err(Error::ValueOutOfRange {
                        what: Argument::Balance,
                    });
                }
                out.push_str("BL");
                // The spec writes the center as `0`. Writing to a `String`
                // cannot fail.
                let _ = match step {
                    0 => write!(out, "0"),
                    ..0 => write!(out, "L{:02}", step.unsigned_abs()),
                    _ => write!(out, "R{step:02}"),
                };
                Ok(())
            }
            Self::BalanceLeft => code(out, "BL", "LEFT"),
            Self::BalanceRight => code(out, "BL", "RIGHT"),
            Self::Effect(on) => code(out, "PSEFF ", on_off_code(on)),
            Self::EffectLevel(level) if (1..=15).contains(&level) => digits(
                out,
                "PSEFF ",
                Argument::EffectLevel,
                u16::from(level),
                MAX_EFFECT_LEVEL,
                2,
            ),
            Self::EffectLevel(_) => Err(Error::ValueOutOfRange {
                what: Argument::EffectLevel,
            }),
            Self::CenterImage(v) => digits(
                out,
                "PSCEI ",
                Argument::CenterImage,
                u16::from(v),
                MAX_TENTHS,
                2,
            ),
            Self::CenterGain(v) => digits(
                out,
                "PSCEG ",
                Argument::CenterGain,
                u16::from(v),
                MAX_TENTHS,
                2,
            ),
            Self::StepUp(step) => write_step(out, step, "UP"),
            Self::StepDown(step) => write_step(out, step, "DOWN"),
            Self::LfeLevel(v) => digits(
                out,
                "PSLFE ",
                Argument::LfeLevel,
                u16::from(v),
                MAX_LFE_LEVEL,
                2,
            ),
            Self::CenterLevel(level) => code(out, "PSCLV ", level.code()),
            Self::CenterSpread(on) => code(out, "PSCES ", on_off_code(on)),
            Self::CenterWidth(v) => digits(
                out,
                "PSCEN ",
                Argument::CenterWidth,
                u16::from(v),
                MAX_CENTER_WIDTH,
                2,
            ),
            Self::CenterWidthCew(v) => digits(
                out,
                "PSCEW ",
                Argument::CenterWidth,
                u16::from(v),
                MAX_CENTER_WIDTH,
                2,
            ),
            Self::LoudnessManagement(on) => code(out, "PSLOM ", on_off_code(on)),
            Self::SpeakerVirtualizer(on) => code(out, "PSSPV ", on_off_code(on)),
            Self::GraphicEq(on) => code(out, "PSGEQ ", on_off_code(on)),
            Self::HeadphoneEq(on) => code(out, "PSHEQ ", on_off_code(on)),
            // No space before the value.
            Self::CinemaEq(on) => code(out, "PSCINEMA EQ.", on_off_code(on)),
            Self::NeuralX(on) => code(out, "PSNEURAL ", on_off_code(on)),
            Self::Dimension(v) => digits(
                out,
                "PSDIM ",
                Argument::Dimension,
                u16::from(v),
                MAX_DIMENSION,
                2,
            ),
            Self::BassSync(v) => digits(
                out,
                "PSBSC ",
                Argument::BassSync,
                u16::from(v),
                MAX_BASS_SYNC,
                2,
            ),
            Self::DialogControl(v) => digits(
                out,
                "PSDIC ",
                Argument::DialogControl,
                u16::from(v),
                MAX_DIALOG_CONTROL,
                2,
            ),
            Self::DelayTime(v) if !is_delay_time_step(v) => Err(Error::ValueOutOfRange {
                what: Argument::DelayTime,
            }),
            Self::DelayTime(v) => digits(out, "PSDEL ", Argument::DelayTime, v, MAX_DELAY_TIME, 3),
            Self::AudioDelay(v) => {
                digits(out, "PSDELAY ", Argument::AudioDelay, v, MAX_AUDIO_DELAY, 3)
            }
            Self::DialogLevelAdjust(on) => code(out, "PSDIL ", on_off_code(on)),
            Self::DialogLevel(db) => decibels(
                out,
                "PSDIL ",
                Argument::DialogLevel,
                db,
                MAX_DIALOG_LEVEL_DB,
            ),
            Self::AudysseyDsx(v) => code(out, "PSDSX ", v.code()),
            Self::StageWidth(db) => decibels(out, "PSSTW ", Argument::StageWidth, db, MAX_STAGE_DB),
            Self::StageHeight(db) => {
                decibels(out, "PSSTH ", Argument::StageHeight, db, MAX_STAGE_DB)
            }
            Self::HeightGain(v) => code(out, "PSPHG ", v.code()),
            Self::ProLogicMode(v) => code(out, "PSMODE:", v.code()),
            Self::SurroundBackMode(v) => code(out, "PSSB:", v.code()),
            Self::FrontHeight(on) => code(out, "PSFH:", on_off_code(on)),
            Self::DynamicCompression(v) => code(out, "PSDCO ", v.code()),
            Self::AutoFlagDetect(on) => code(out, "PSAFD ", on_off_code(on)),
        }
    }
}

/// A setting that the receiver raises or lowers by one step of its own.
///
/// Which receivers have a setting: see the variant of [`SoundSettingValue`]
/// with the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SoundStep {
    /// Audio delay (lip sync).
    AudioDelay,
    /// Delay time.
    DelayTime,
    /// Dialog control.
    DialogControl,
    /// Dimension.
    Dimension,
    /// Center width with the name `PSCEN`.
    CenterWidth,
    /// Center width with the name `PSCEW`.
    CenterWidthCew,
    /// LFE level.
    LfeLevel,
    /// Bass sync.
    BassSync,
    /// Auro-Matic strength.
    AuroMaticStrength,
    /// Level of the center speaker.
    CenterLevel,
    /// Level of subwoofer 1 to 4.
    SubwooferLevel(u8),
    /// Effect level.
    EffectLevel,
    /// Center image.
    CenterImage,
    /// Center gain.
    CenterGain,
    /// Dialog level.
    DialogLevel,
    /// Stage width of Audyssey DSX.
    StageWidth,
    /// Stage height of Audyssey DSX.
    StageHeight,
}

fn write_step(out: &mut String, step: SoundStep, direction: &str) -> Result<(), Error> {
    let name = match step {
        SoundStep::AudioDelay => "PSDELAY",
        SoundStep::DelayTime => "PSDEL",
        SoundStep::DialogControl => "PSDIC",
        SoundStep::Dimension => "PSDIM",
        SoundStep::CenterWidth => "PSCEN",
        SoundStep::CenterWidthCew => "PSCEW",
        SoundStep::LfeLevel => "PSLFE",
        SoundStep::BassSync => "PSBSC",
        SoundStep::AuroMaticStrength => "PSAUROST",
        SoundStep::CenterLevel => "PSCLV",
        SoundStep::SubwooferLevel(1) => "PSSWL",
        SoundStep::SubwooferLevel(2) => "PSSWL2",
        SoundStep::SubwooferLevel(3) => "PSSWL3",
        SoundStep::SubwooferLevel(4) => "PSSWL4",
        SoundStep::SubwooferLevel(_) => {
            return Err(Error::ValueOutOfRange {
                what: Argument::SubwooferNumber,
            });
        }
        SoundStep::EffectLevel => "PSEFF",
        SoundStep::CenterImage => "PSCEI",
        SoundStep::CenterGain => "PSCEG",
        SoundStep::DialogLevel => "PSDIL",
        SoundStep::StageWidth => "PSSTW",
        SoundStep::StageHeight => "PSSTH",
    };
    out.push_str(name);
    out.push(' ');
    out.push_str(direction);
    Ok(())
}

#[allow(
    clippy::unnecessary_wraps,
    reason = "the arms of `SoundSettingValue::write_text` return its result"
)]
fn code(out: &mut String, start: &str, value: &str) -> Result<(), Error> {
    out.push_str(start);
    out.push_str(value);
    Ok(())
}

/// Returns true if `ms` is on a step of the delay time: 0 to 60 by 3, then
/// by 10. The caller checks the range.
const fn is_delay_time_step(ms: u16) -> bool {
    if ms <= 60 {
        ms.is_multiple_of(3)
    } else {
        ms.is_multiple_of(10)
    }
}

/// Writes a number with leading zeros.
fn digits(
    out: &mut String,
    start: &str,
    what: Argument,
    value: u16,
    max: u16,
    width: usize,
) -> Result<(), Error> {
    if value > max {
        return Err(Error::ValueOutOfRange { what });
    }
    out.push_str(start);
    // Writing to a `String` cannot fail.
    let _ = write!(out, "{value:0width$}");
    Ok(())
}

/// Writes a level in dB from `-max` to `max`, with 50 for 0 dB. `max` is
/// below 40, so the number has two digits.
fn decibels(out: &mut String, start: &str, what: Argument, db: i8, max: i8) -> Result<(), Error> {
    if !(-max..=max).contains(&db) {
        return Err(Error::ValueOutOfRange { what });
    }
    out.push_str(start);
    // Writing to a `String` cannot fail.
    let _ = write!(out, "{}", 50 + i16::from(db));
    Ok(())
}

/// Writes a frequency that must be one of the allowed values, with three
/// digits.
fn hertz(
    out: &mut String,
    start: &str,
    what: Argument,
    hz: u16,
    allowed: &[u16],
) -> Result<(), Error> {
    if !allowed.contains(&hz) {
        return Err(Error::ValueOutOfRange { what });
    }
    digits(out, start, what, hz, u16::MAX, 3)
}

/// Reads a balance answer: `L12` to `L01` (or `L1`), `0`, `00` or `000`
/// for the center, `R01` (or `R1`) to `R12`.
fn balance_answer(text: &str) -> Option<i8> {
    let (sign, digits) = match text.as_bytes().first()? {
        b'L' => (-1, &text[1..]),
        b'R' => (1, &text[1..]),
        _ => (0, text),
    };
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let step: i8 = digits.parse().ok()?;
    match (sign, step) {
        (0, 0) => Some(0),
        (0, _) | (_, 0) => None,
        (sign, step) if step <= MAX_BALANCE => Some(sign * step),
        _ => None,
    }
}

/// Reads two digits where 50 is 0 dB, from `-max` to `max` dB.
fn decibels_answer(text: &str, max: i8) -> Option<i8> {
    if text.len() != 2 {
        return None;
    }
    let db = number::<i8>(text, 99)? - 50;
    (-max..=max).contains(&db).then_some(db)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telnet::changes_speaker_setting;

    /// The text of a setting. Also checks that the setting and its text give
    /// the same answer about a speaker setting.
    fn written(value: SoundSettingValue) -> Result<String, Error> {
        let mut out = String::new();
        value.write(&mut out)?;
        assert_eq!(
            value.changes_speaker_setting(),
            changes_speaker_setting(&out),
            "{value:?}"
        );
        Ok(out)
    }

    #[test]
    fn swl_on_and_off_set_the_level_adjust() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("SWL", "ON"));
        assert_eq!(settings.subwoofer_level_adjust, Some(true));
        assert!(settings.apply("SWL", "50"));
        assert!(settings.apply("SWL", "OFF"));
        assert_eq!(settings.subwoofer_level_adjust, Some(false));
        assert!(settings.subwoofer_levels[0].is_some());
    }

    #[test]
    fn values_follow_the_reported_form() {
        let mut settings = SoundSettings::default();
        assert_eq!(
            settings.subwoofer_value(true),
            SoundSettingValue::Subwoofer(true)
        );
        assert_eq!(
            settings.mdax_value(Mdax::Medium),
            SoundSettingValue::Mdax(Mdax::Medium)
        );
        settings.apply_subwoofer_cv(false);
        settings.apply("MDAX", "MED");
        assert_eq!(
            settings.subwoofer_value(true),
            SoundSettingValue::SubwooferCv(true)
        );
        assert_eq!(
            settings.mdax_value(Mdax::Medium),
            SoundSettingValue::MdaxMediumMed
        );
        assert_eq!(
            settings.mdax_value(Mdax::Low),
            SoundSettingValue::Mdax(Mdax::Low)
        );
    }

    #[test]
    fn mdax_medium_reads_both_texts() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("MDAX", "MID"));
        assert_eq!(settings.mdax, Some(Mdax::Medium));
        assert!(!settings.mdax_medium_med);
        assert_eq!(
            settings.mdax_value(Mdax::Medium),
            SoundSettingValue::Mdax(Mdax::Medium)
        );
        let mut settings = SoundSettings::default();
        assert!(settings.apply("MDAX", "MED"));
        assert_eq!(settings.mdax, Some(Mdax::Medium));
        assert!(settings.mdax_medium_med);
        assert!(!settings.apply("MDAX", "MED"));
        // Other levels keep the text of medium.
        assert!(settings.apply("MDAX", "LOW"));
        assert!(settings.mdax_medium_med);
        assert!(settings.apply("MDAX", "MED"));
        // `MID` keeps the form: the receiver used `MED` before.
        assert!(!settings.apply("MDAX", "MID"));
        assert_eq!(settings.mdax, Some(Mdax::Medium));
        assert!(settings.mdax_medium_med);
        // An unknown text does not change the level.
        settings.apply("MDAX", "MIDDLE");
        assert_eq!(settings.mdax, Some(Mdax::Medium));
    }

    #[test]
    fn typed_values() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("RSTR", "LOW"));
        assert!(!settings.apply("RSTR", "LOW  "));
        assert!(settings.apply("RSTR", "OFF"));
        assert_eq!(settings.audio_restorer, Some(AudioRestorer::Off));
        assert!(settings.apply("RSZ", "ML"));
        assert!(settings.apply("DEH", "HIGH"));
        assert!(settings.apply("SURLEV", "HEV"));
        assert!(settings.apply("DIM", "03"));
        assert!(settings.apply("CEN", "07"));
        assert_eq!(settings.center_width_name, Some(CenterWidthName::Cen));
        assert!(!settings.apply("CEN", "07"));
        assert!(settings.apply("CEW", "07"));
        assert_eq!(settings.center_width_name, Some(CenterWidthName::Cew));
        assert!(!settings.apply("CEW", "07"));
        assert!(settings.apply("CEW", "02"));
        assert_eq!(settings.center_width, Some(2));
        assert_eq!(
            settings.surround_level,
            Some(SurroundLevelCompensation::Heavy)
        );
        assert_eq!(settings.dimension, Some(3));
        assert!(settings.apply("DRC", "HI"));
        assert!(settings.apply("AUROMODE", "EXP"));
        assert!(settings.apply("AUROPR", "SPE"));
        assert!(settings.apply("SP:", "HF"));
        assert!(settings.apply("IMAX", "AUTO"));
        assert!(settings.apply("IMAXAUD", "MANUAL"));
        assert!(settings.apply("IMAXSWO", "L+M"));
        assert_eq!(settings.room_size, Some(RoomSize::MediumLarge));
        assert_eq!(settings.dialog_enhancer, Some(DialogEnhancerLevel::High));
        assert_eq!(settings.drc, Some(Drc::High));
        assert_eq!(settings.auro_3d_mode, Some(Auro3dMode::ChannelExpansion));
        assert_eq!(settings.auro_matic_preset, Some(AuroMatic3dPreset::Speech));
        assert_eq!(
            settings.effect_speakers,
            Some(EffectSpeakerSelection::HeightAndFloor)
        );
        assert_eq!(settings.imax, Some(ImaxMode::Auto));
        assert_eq!(settings.imax_audio, Some(ImaxAudio::Manual));
        assert_eq!(
            settings.imax_subwoofer_output,
            Some(ImaxSubwooferOutput::LfeAndMain)
        );
        assert_eq!(settings.other, BTreeMap::new());
    }

    #[test]
    fn on_off_values() {
        let mut settings = SoundSettings::default();
        for name in [
            "IMAXSWM", "SWR", "CES", "LOM", "SPV", "GEQ", "HEQ", "NEURAL", "PAN",
        ] {
            assert!(settings.apply(name, "ON"), "{name}");
        }
        assert!(settings.apply("CINEMA", "EQ.OFF"));
        assert!(!settings.apply("CINEMA", "EQ.OFF"));
        assert_eq!(settings.cinema_eq, Some(false));
        assert_eq!(settings.imax_subwoofer_mode, Some(true));
        assert_eq!(settings.subwoofer, Some(true));
        assert_eq!(settings.center_spread, Some(true));
        assert_eq!(settings.loudness_management, Some(true));
        assert_eq!(settings.speaker_virtualizer, Some(true));
        assert_eq!(settings.graphic_eq, Some(true));
        assert_eq!(settings.headphone_eq, Some(true));
        assert_eq!(settings.neural_x, Some(true));
        assert_eq!(settings.panorama, Some(true));
    }

    #[test]
    fn front_speakers() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("FRONT", "SPA"));
        assert!(settings.apply("FRONT", "A+B"));
        assert_eq!(settings.front_speakers, Some(FrontSpeakers::Both));
    }

    #[test]
    fn effect_center_image_and_gain() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("EFF", "ON"));
        assert!(settings.apply("EFF", "10"));
        assert!(settings.apply("CEI", "07"));
        assert!(settings.apply("CEG", "10"));
        assert_eq!(settings.effect, Some(true));
        assert_eq!(settings.effect_level, Some(10));
        assert_eq!(settings.center_image, Some(7));
        assert_eq!(settings.center_gain, Some(10));
        assert!(!settings.apply("EFF", "10"));
        assert!(settings.apply("EFF", "OFF"));
        // A value outside the range is kept as text.
        assert!(settings.apply("EFF", "16"));
        assert_eq!(settings.effect_level, Some(10));
        assert_eq!(settings.other["EFF"], "16");
        // The on/off value does not replace the kept number.
        assert!(settings.apply("EFF", "ON"));
        assert!(!settings.apply("EFF", "ON"));
        assert_eq!(settings.other["EFF"], "16");
        // A known value removes the kept text, and that is a change.
        assert!(settings.apply("EFF", "10"));
        assert!(!settings.other.contains_key("EFF"));
        assert!(!settings.apply("EFF", "10"));
    }

    #[test]
    fn step_and_effect_texts() {
        let text = written;
        let cases = [
            (SoundSettingValue::Effect(true), "PSEFF ON"),
            (SoundSettingValue::EffectLevel(1), "PSEFF 01"),
            (SoundSettingValue::EffectLevel(15), "PSEFF 15"),
            (SoundSettingValue::CenterImage(10), "PSCEI 10"),
            (SoundSettingValue::CenterGain(0), "PSCEG 00"),
            (
                SoundSettingValue::StepUp(SoundStep::AudioDelay),
                "PSDELAY UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::AudioDelay),
                "PSDELAY DOWN",
            ),
            (SoundSettingValue::StepUp(SoundStep::DelayTime), "PSDEL UP"),
            (
                SoundSettingValue::StepUp(SoundStep::DialogControl),
                "PSDIC UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::Dimension),
                "PSDIM DOWN",
            ),
            (
                SoundSettingValue::StepUp(SoundStep::CenterWidth),
                "PSCEN UP",
            ),
            (SoundSettingValue::StepUp(SoundStep::LfeLevel), "PSLFE UP"),
            (
                SoundSettingValue::StepDown(SoundStep::BassSync),
                "PSBSC DOWN",
            ),
            (
                SoundSettingValue::StepUp(SoundStep::AuroMaticStrength),
                "PSAUROST UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::CenterLevel),
                "PSCLV DOWN",
            ),
            (
                SoundSettingValue::StepUp(SoundStep::SubwooferLevel(1)),
                "PSSWL UP",
            ),
            (
                SoundSettingValue::StepUp(SoundStep::SubwooferLevel(2)),
                "PSSWL2 UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::SubwooferLevel(4)),
                "PSSWL4 DOWN",
            ),
            (
                SoundSettingValue::StepUp(SoundStep::EffectLevel),
                "PSEFF UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::CenterImage),
                "PSCEI DOWN",
            ),
            (SoundSettingValue::StepUp(SoundStep::CenterGain), "PSCEG UP"),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
        for (value, what) in [
            (SoundSettingValue::EffectLevel(0), Argument::EffectLevel),
            (SoundSettingValue::EffectLevel(16), Argument::EffectLevel),
            (SoundSettingValue::CenterImage(11), Argument::CenterImage),
            (SoundSettingValue::CenterGain(11), Argument::CenterGain),
            (
                SoundSettingValue::StepUp(SoundStep::SubwooferLevel(0)),
                Argument::SubwooferNumber,
            ),
            (
                SoundSettingValue::StepDown(SoundStep::SubwooferLevel(5)),
                Argument::SubwooferNumber,
            ),
        ] {
            assert_eq!(
                text(value),
                Err(Error::ValueOutOfRange { what }),
                "{value:?}"
            );
        }
    }

    #[test]
    fn tactile_transducer_values() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("TTR", "OFF"));
        assert!(settings.apply("TTRLEV", "50"));
        assert!(settings.apply("TTRLPF", "080"));
        assert_eq!(settings.tactile_transducer, Some(false));
        assert_eq!(settings.tactile_level.map(ChannelLevel::db), Some(0.0));
        assert_eq!(settings.tactile_low_pass, Some(80));
        assert!(settings.apply("TTR", "ON"));
        assert!(!settings.apply("TTR", "ON"));
    }

    #[test]
    fn numbers_and_levels() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("BSC", "10"));
        assert!(settings.apply("LFE", "03"));
        assert!(settings.apply("DIC", "06"));
        assert!(settings.apply("AUROST", "15"));
        assert!(settings.apply("DEL", "300"));
        assert!(settings.apply("DELAY", "200"));
        assert!(settings.apply("IMAXHPF", "080"));
        assert!(settings.apply("IMAXLPF", "120"));
        assert!(settings.apply("SWL", "495"));
        assert!(settings.apply("SWL2", "48"));
        assert!(settings.apply("CLV", "505"));
        assert_eq!(settings.center_level.map(ChannelLevel::db), Some(0.5));
        assert_eq!(settings.bass_sync, Some(10));
        assert_eq!(settings.lfe_level, Some(3));
        assert_eq!(settings.dialog_control, Some(6));
        assert_eq!(settings.auro_matic_strength, Some(15));
        assert_eq!(settings.delay_time, Some(300));
        assert_eq!(settings.audio_delay, Some(200));
        assert_eq!(settings.imax_high_pass, Some(80));
        assert_eq!(settings.imax_low_pass, Some(120));
        assert_eq!(
            settings.subwoofer_levels[0].map(ChannelLevel::db),
            Some(-0.5)
        );
        assert_eq!(
            settings.subwoofer_levels[1].map(ChannelLevel::db),
            Some(-2.0)
        );
        assert_eq!(settings.subwoofer_levels[2], None);
        assert_eq!(settings.other, BTreeMap::new());
    }

    #[test]
    fn unknown_names_and_values_are_kept_as_text() {
        let mut settings = SoundSettings::default();
        // A name that is not known.
        assert!(settings.apply("XYZ", "HEV"));
        assert!(!settings.apply("XYZ", "HEV"));
        assert!(settings.apply("XYZ", "LIT"));
        // A known name with a value that is not known: the typed value stays.
        assert!(settings.apply("RSTR", "LOW"));
        assert!(settings.apply("RSTR", "ULTRA"));
        assert!(settings.apply("BSC", "99"));
        assert!(settings.apply("SWL", "00"));
        assert_eq!(settings.audio_restorer, Some(AudioRestorer::Low));
        assert_eq!(settings.bass_sync, None);
        assert_eq!(settings.other["XYZ"], "LIT");
        assert_eq!(settings.other["RSTR"], "ULTRA");
        assert_eq!(settings.other["BSC"], "99");
        assert_eq!(settings.other["SWL"], "00");
        // A known value removes the kept text of its name.
        assert!(settings.apply("RSTR", "LOW"));
        assert_eq!(settings.audio_restorer, Some(AudioRestorer::Low));
        assert!(!settings.other.contains_key("RSTR"));
        assert_eq!(settings.other["XYZ"], "LIT");
        // The on/off value of a name with a number keeps the text. A known
        // number removes it.
        assert!(settings.apply("SWL", "ON"));
        assert_eq!(settings.other["SWL"], "00");
        assert!(settings.apply("SWL", "50"));
        assert!(!settings.other.contains_key("SWL"));
    }

    #[test]
    fn bad_text_is_ignored() {
        let mut settings = SoundSettings::default();
        for (name, value) in [
            ("RSTR", "?"),
            ("RSTR", ""),
            // The steps of a command are not values.
            ("DELAY", "UP"),
            ("DELAY", "DOWN"),
            ("", "x"),
            ("A-B", "x"),
            ("SOMETHINGVERYLONGNAME", "1"),
        ] {
            assert!(!settings.apply(name, value), "{name} {value}");
        }
        assert_eq!(settings, SoundSettings::default());
    }

    #[test]
    fn front_speaker_preset_and_tactile_texts() {
        let text = written;
        let cases = [
            (SoundSettingValue::TactileTransducer(true), "SSTTR ON"),
            (SoundSettingValue::TactileTransducer(false), "SSTTR OFF"),
            (
                SoundSettingValue::FrontSpeakers(FrontSpeakers::Both),
                "PSFRONT A+B",
            ),
            (
                SoundSettingValue::FrontSpeakers(FrontSpeakers::B),
                "PSFRONT SPB",
            ),
            (
                SoundSettingValue::SpeakerPreset(SpeakerPreset::Two),
                "SPPR 2",
            ),
            (SoundSettingValue::TactileLevelUp, "SSTTRLEV UP"),
            (SoundSettingValue::TactileLevelDown, "SSTTRLEV DOWN"),
            (SoundSettingValue::TactileLowPass(80), "SSTTRLPF 080"),
            (SoundSettingValue::TactileLowPass(250), "SSTTRLPF 250"),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
    }

    #[test]
    fn setter_texts() {
        let level = |half_db| ChannelLevel::from_half_db(half_db).unwrap();
        let text = written;
        let cases = [
            (
                SoundSettingValue::AudioRestorer(AudioRestorer::High),
                "PSRSTR HI",
            ),
            (
                SoundSettingValue::RoomSize(RoomSize::MediumLarge),
                "PSRSZ ML",
            ),
            (
                SoundSettingValue::SurroundLevel(SurroundLevelCompensation::Heavy),
                "PSSURLEV HEV",
            ),
            (
                SoundSettingValue::DialogEnhancer(DialogEnhancerLevel::Medium),
                "PSDEH MED",
            ),
            (SoundSettingValue::Drc(Drc::Auto), "PSDRC AUTO"),
            (
                SoundSettingValue::Auro3dMode(Auro3dMode::Direct),
                "PSAUROMODE DRCT",
            ),
            (
                SoundSettingValue::AuroMaticPreset(AuroMatic3dPreset::Large),
                "PSAUROPR LAR",
            ),
            (SoundSettingValue::AuroMaticStrength(5), "PSAUROST 05"),
            (
                SoundSettingValue::EffectSpeakers(EffectSpeakerSelection::Floor),
                "PSSP:FL",
            ),
            (SoundSettingValue::Mdax(Mdax::High), "PSMDAX HI"),
            (SoundSettingValue::Mdax(Mdax::Medium), "PSMDAX MID"),
            (SoundSettingValue::MdaxMediumMed, "PSMDAX MED"),
            (
                SoundSettingValue::DacFilter(DacFilter::Mode2),
                "PSDACFIL MODE2",
            ),
            (SoundSettingValue::Imax(ImaxMode::Auto), "PSIMAX AUTO"),
            (
                SoundSettingValue::ImaxAudio(ImaxAudio::Manual),
                "PSIMAXAUD MANUAL",
            ),
            (
                SoundSettingValue::ImaxSubwooferOutput(ImaxSubwooferOutput::LfeAndMain),
                "PSIMAXSWO L+M",
            ),
            (SoundSettingValue::ImaxSubwooferMode(true), "PSIMAXSWM ON"),
            (SoundSettingValue::ImaxHighPass(80), "PSIMAXHPF 080"),
            (SoundSettingValue::ImaxLowPass(250), "PSIMAXLPF 250"),
            (SoundSettingValue::ImaxHighPass(70), "PSIMAXHPF 070"),
            (SoundSettingValue::ImaxLowPass(70), "PSIMAXLPF 070"),
            (SoundSettingValue::AuroMaticStrength(16), "PSAUROST 16"),
            (SoundSettingValue::Subwoofer(false), "PSSWR OFF"),
            (SoundSettingValue::SubwooferCv(true), "CVSW ON"),
            (SoundSettingValue::SubwooferLevelAdjust(false), "PSSWL OFF"),
            (
                SoundSettingValue::SubwooferLevel {
                    number: 1,
                    level: level(-1),
                },
                "PSSWL 495",
            ),
            (
                SoundSettingValue::SubwooferLevel {
                    number: 4,
                    level: level(0),
                },
                "PSSWL4 50",
            ),
            (SoundSettingValue::LfeLevel(3), "PSLFE 03"),
            (SoundSettingValue::CenterLevel(level(2)), "PSCLV 51"),
            (SoundSettingValue::CenterSpread(true), "PSCES ON"),
            (SoundSettingValue::CenterWidth(7), "PSCEN 07"),
            (SoundSettingValue::LoudnessManagement(false), "PSLOM OFF"),
            (SoundSettingValue::SpeakerVirtualizer(true), "PSSPV ON"),
            (SoundSettingValue::GraphicEq(true), "PSGEQ ON"),
            (SoundSettingValue::HeadphoneEq(false), "PSHEQ OFF"),
            (SoundSettingValue::CinemaEq(true), "PSCINEMA EQ.ON"),
            (SoundSettingValue::NeuralX(true), "PSNEURAL ON"),
            (SoundSettingValue::Panorama(false), "PSPAN OFF"),
            (SoundSettingValue::Dimension(3), "PSDIM 03"),
            (SoundSettingValue::BassSync(16), "PSBSC 16"),
            (SoundSettingValue::DialogControl(6), "PSDIC 06"),
            (SoundSettingValue::DelayTime(6), "PSDEL 006"),
            (SoundSettingValue::DelayTime(60), "PSDEL 060"),
            (SoundSettingValue::DelayTime(70), "PSDEL 070"),
            (SoundSettingValue::DelayTime(300), "PSDEL 300"),
            (SoundSettingValue::AudioDelay(500), "PSDELAY 500"),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
    }

    #[test]
    fn tactile_channel_lfe_input_and_balance_texts() {
        let text = written;
        let cases = [
            (SoundSettingValue::TactileChannel(true), "CVTTR ON"),
            (
                SoundSettingValue::TactileChannelLevel(ChannelLevel::from_half_db(24).unwrap()),
                "CVTTR 62",
            ),
            (SoundSettingValue::TactileChannelUp, "CVTTR UP"),
            (SoundSettingValue::TactileChannelDown, "CVTTR DOWN"),
            (SoundSettingValue::LfeExternalInput(0), "PSLFL 00"),
            (SoundSettingValue::LfeExternalInput(15), "PSLFL 15"),
            (SoundSettingValue::Balance(-12), "BLL12"),
            (SoundSettingValue::Balance(-1), "BLL01"),
            (SoundSettingValue::Balance(0), "BL0"),
            (SoundSettingValue::Balance(1), "BLR01"),
            (SoundSettingValue::Balance(12), "BLR12"),
            (SoundSettingValue::BalanceLeft, "BLLEFT"),
            (SoundSettingValue::BalanceRight, "BLRIGHT"),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
    }

    #[test]
    fn balance_answers() {
        for (text, step) in [
            ("L12", Some(-12)),
            ("L01", Some(-1)),
            ("L1", Some(-1)),
            ("0", Some(0)),
            ("00", Some(0)),
            ("000", Some(0)),
            ("R1", Some(1)),
            ("R01", Some(1)),
            ("R12", Some(12)),
            ("R13", None),
            ("L00", None),
            ("R", None),
            ("5", None),
            ("", None),
            ("X01", None),
            ("R0001", None),
        ] {
            assert_eq!(balance_answer(text), step, "{text:?}");
        }
        let mut settings = SoundSettings::default();
        assert!(settings.apply_balance("R03"));
        assert!(!settings.apply_balance("R3"));
        assert!(!settings.apply_balance("?"));
        assert_eq!(settings.balance, Some(3));
    }

    #[test]
    fn setters_reject_numbers_out_of_range() {
        let level = ChannelLevel::from_half_db(0).unwrap();
        for (value, what) in [
            (
                SoundSettingValue::AuroMaticStrength(17),
                Argument::AuroMaticStrength,
            ),
            (
                SoundSettingValue::LfeExternalInput(3),
                Argument::LfeExternalInput,
            ),
            (
                SoundSettingValue::LfeExternalInput(20),
                Argument::LfeExternalInput,
            ),
            (SoundSettingValue::Balance(13), Argument::Balance),
            (SoundSettingValue::Balance(-13), Argument::Balance),
            (SoundSettingValue::Balance(i8::MIN), Argument::Balance),
            (SoundSettingValue::ImaxHighPass(65), Argument::ImaxHighPass),
            (SoundSettingValue::ImaxLowPass(40), Argument::ImaxLowPass),
            (
                SoundSettingValue::SubwooferLevel { number: 0, level },
                Argument::SubwooferNumber,
            ),
            (
                SoundSettingValue::SubwooferLevel { number: 5, level },
                Argument::SubwooferNumber,
            ),
            (SoundSettingValue::LfeLevel(11), Argument::LfeLevel),
            (
                SoundSettingValue::TactileLowPass(70),
                Argument::TactileLowPass,
            ),
            (
                SoundSettingValue::TactileLowPass(0),
                Argument::TactileLowPass,
            ),
            (SoundSettingValue::CenterWidth(8), Argument::CenterWidth),
            (SoundSettingValue::Dimension(7), Argument::Dimension),
            (SoundSettingValue::BassSync(17), Argument::BassSync),
            (SoundSettingValue::DialogControl(7), Argument::DialogControl),
            (SoundSettingValue::DelayTime(301), Argument::DelayTime),
            (SoundSettingValue::DelayTime(5), Argument::DelayTime),
            (SoundSettingValue::DelayTime(61), Argument::DelayTime),
            (SoundSettingValue::DelayTime(65), Argument::DelayTime),
            (SoundSettingValue::DelayTime(310), Argument::DelayTime),
            (SoundSettingValue::AudioDelay(501), Argument::AudioDelay),
        ] {
            let mut out = String::new();
            assert_eq!(
                value.write(&mut out),
                Err(Error::ValueOutOfRange { what }),
                "{value:?}"
            );
        }
    }

    #[test]
    fn older_receiver_texts() {
        let text = written;
        let cases = [
            (SoundSettingValue::DialogLevelAdjust(true), "PSDIL ON"),
            (SoundSettingValue::DialogLevelAdjust(false), "PSDIL OFF"),
            (SoundSettingValue::DialogLevel(-12), "PSDIL 38"),
            (SoundSettingValue::DialogLevel(0), "PSDIL 50"),
            (SoundSettingValue::DialogLevel(12), "PSDIL 62"),
            (
                SoundSettingValue::StepUp(SoundStep::DialogLevel),
                "PSDIL UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::DialogLevel),
                "PSDIL DOWN",
            ),
            (
                SoundSettingValue::AudysseyDsx(AudysseyDsx::HeightAndWide),
                "PSDSX ONHW",
            ),
            (
                SoundSettingValue::AudysseyDsx(AudysseyDsx::Height),
                "PSDSX ONH",
            ),
            (
                SoundSettingValue::AudysseyDsx(AudysseyDsx::Wide),
                "PSDSX ONW",
            ),
            (
                SoundSettingValue::AudysseyDsx(AudysseyDsx::Off),
                "PSDSX OFF",
            ),
            (SoundSettingValue::StageWidth(-10), "PSSTW 40"),
            (SoundSettingValue::StageWidth(10), "PSSTW 60"),
            (SoundSettingValue::StepUp(SoundStep::StageWidth), "PSSTW UP"),
            (
                SoundSettingValue::StepDown(SoundStep::StageWidth),
                "PSSTW DOWN",
            ),
            (SoundSettingValue::StageHeight(-10), "PSSTH 40"),
            (SoundSettingValue::StageHeight(3), "PSSTH 53"),
            (
                SoundSettingValue::StepUp(SoundStep::StageHeight),
                "PSSTH UP",
            ),
            (
                SoundSettingValue::StepDown(SoundStep::StageHeight),
                "PSSTH DOWN",
            ),
            (
                SoundSettingValue::HeightGain(PliizHeightGain::Low),
                "PSPHG LOW",
            ),
            (
                SoundSettingValue::HeightGain(PliizHeightGain::Medium),
                "PSPHG MID",
            ),
            (
                SoundSettingValue::HeightGain(PliizHeightGain::High),
                "PSPHG HI",
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
        for (value, what) in [
            (SoundSettingValue::DialogLevel(-13), Argument::DialogLevel),
            (SoundSettingValue::DialogLevel(13), Argument::DialogLevel),
            (
                SoundSettingValue::DialogLevel(i8::MIN),
                Argument::DialogLevel,
            ),
            (SoundSettingValue::StageWidth(-11), Argument::StageWidth),
            (SoundSettingValue::StageWidth(11), Argument::StageWidth),
            (SoundSettingValue::StageHeight(-11), Argument::StageHeight),
            (
                SoundSettingValue::StageHeight(i8::MAX),
                Argument::StageHeight,
            ),
        ] {
            let mut out = String::new();
            assert_eq!(
                value.write(&mut out),
                Err(Error::ValueOutOfRange { what }),
                "{value:?}"
            );
            assert!(out.is_empty(), "{value:?}");
        }
    }

    #[test]
    fn a_value_that_is_refused_leaves_the_text_as_it_was() {
        let mut out = String::from("PSBAS 50");
        assert!(SoundSettingValue::StageWidth(11).write(&mut out).is_err());
        assert_eq!(out, "PSBAS 50");
    }

    #[test]
    fn older_receiver_answers() {
        let mut settings = SoundSettings::default();
        assert!(settings.apply("DIL", "47"));
        assert!(!settings.apply("DIL", "47"));
        assert!(settings.apply("DIL", "ON"));
        assert!(settings.apply("DSX", "ONW"));
        assert!(settings.apply("STW", "40"));
        assert!(settings.apply("STH", "60"));
        assert!(settings.apply("PHG", "MID"));
        assert_eq!(settings.dialog_level, Some(-3));
        assert_eq!(settings.dialog_level_adjust, Some(true));
        assert_eq!(settings.audyssey_dsx, Some(AudysseyDsx::Wide));
        assert_eq!(settings.stage_width, Some(-10));
        assert_eq!(settings.stage_height, Some(10));
        assert_eq!(settings.height_gain, Some(PliizHeightGain::Medium));
        assert!(settings.other.is_empty());
        // Values out of range or of an unknown form are kept as text.
        for (name, value) in [
            ("DIL", "37"),
            ("DIL", "5"),
            ("STW", "61"),
            ("STH", "x0"),
            ("DSX", "ON"),
        ] {
            settings.apply(name, value);
            assert_eq!(settings.other[name], value, "{name} {value}");
        }
        // The on/off value keeps the text of the level. A known level
        // removes it.
        assert!(settings.apply("DIL", "OFF"));
        assert_eq!(settings.other["DIL"], "5");
        assert!(settings.apply("DIL", "50"));
        assert!(!settings.other.contains_key("DIL"));
        assert!(settings.apply("DIL", "47"));
        assert_eq!(settings.dialog_level, Some(-3));
        assert_eq!(settings.stage_width, Some(-10));
    }

    #[test]
    fn older_mode_texts() {
        let text = written;
        let cases = [
            (
                SoundSettingValue::ProLogicMode(ProLogicMode::ProLogic),
                "PSMODE:PRO LOGIC",
            ),
            (
                SoundSettingValue::ProLogicMode(ProLogicMode::Height),
                "PSMODE:HEIGHT",
            ),
            (
                SoundSettingValue::SurroundBackMode(SurroundBackMode::MatrixOn),
                "PSSB:MTRX ON",
            ),
            (
                SoundSettingValue::SurroundBackMode(SurroundBackMode::Pl2xCinema),
                "PSSB:PL2X CINEMA",
            ),
            (SoundSettingValue::FrontHeight(true), "PSFH:ON"),
            (SoundSettingValue::FrontHeight(false), "PSFH:OFF"),
            (
                SoundSettingValue::DynamicCompression(DynamicCompression::High),
                "PSDCO HIGH",
            ),
            (SoundSettingValue::AutoFlagDetect(true), "PSAFD ON"),
            (SoundSettingValue::AutoFlagDetect(false), "PSAFD OFF"),
            (
                SoundSettingValue::EffectSpeakers(EffectSpeakerSelection::Off),
                "PSSP:OFF",
            ),
        ];
        for (value, expected) in cases {
            assert_eq!(text(value).as_deref(), Ok(expected), "{value:?}");
        }
    }

    #[test]
    fn the_other_table_has_a_limit() {
        let mut settings = SoundSettings::default();
        for n in 0..300 {
            settings.apply(&format!("X{n}"), "1");
        }
        assert_eq!(settings.other.len(), MAX_OTHER);
    }
}
