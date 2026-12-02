//! Settings with two values, and the command that switches to the other one.

use crate::telnet::{Command, Query};
use crate::{
    BluetoothOutputMode, DeviceSettingValue, ImaxAudio, ImaxMode, Power, SoundSettingValue,
    SpeakerPreset, State, Zone,
};

/// A setting with two values. [`Toggle::command`] gives the command that
/// switches it to the other value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Toggle {
    /// Power of a zone: on, or standby. A zone that is off counts as
    /// standby.
    Power(Zone),
    /// The setup menu: open or closed. Only telnet reports the menu, so an
    /// unknown value counts as closed: [`Toggle::command`] opens the menu.
    SetupMenu,
    /// Speaker preset 1 or 2.
    SpeakerPreset,
    /// Bluetooth transmitter: on or off.
    BluetoothTransmitter,
    /// Bluetooth output: Bluetooth and speakers, or Bluetooth only.
    BluetoothOutput,
    /// `InstaPrevue`: shown or hidden.
    InstaPrevue,
    /// Audyssey Dynamic EQ: on or off.
    DynamicEq,
    /// Audyssey LFC: on or off.
    Lfc,
    /// Tactile transducer: on or off.
    TactileTransducer,
    /// Tactile transducer channel: on or off. The value comes with `CVTTR ?`
    /// (Sound group).
    TactileChannel,
    /// Graphic EQ: on or off.
    GraphicEq,
    /// Headphone EQ: on or off.
    HeadphoneEq,
    /// Neural:X: on or off.
    NeuralX,
    /// IMAX mode: off or auto. [`ImaxMode::On`] counts as auto.
    Imax,
    /// IMAX audio settings: auto or manual.
    ImaxAudio,
    /// Cinema EQ: on or off.
    CinemaEq,
    /// Center spread: on or off.
    CenterSpread,
    /// Loudness management: on or off.
    LoudnessManagement,
    /// Speaker virtualizer: on or off.
    SpeakerVirtualizer,
    /// Subwoofer: on or off. Receivers that use `CVSW` report it in the `CV?`
    /// answer (Sound group). The docs of `TelnetConfig::query_groups` in
    /// `denon-marantz` tell when it asks `CV?`.
    Subwoofer,
    /// Front height: on or off.
    FrontHeight,
    /// Auto flag detect: on or off.
    AutoFlagDetect,
    /// Dialog level adjust: on or off. The value comes with `PSDIL ?` (Sound
    /// group).
    DialogLevelAdjust,
    /// Subwoofer level adjust: on or off. The value comes with `PSSWL ?`
    /// (Sound group).
    SubwooferLevelAdjust,
}

impl Toggle {
    /// All toggles, with [`Toggle::Power`] for each zone.
    pub const ALL: &[Self] = &[
        Self::Power(Zone::Main),
        Self::Power(Zone::Zone2),
        Self::Power(Zone::Zone3),
        Self::SetupMenu,
        Self::SpeakerPreset,
        Self::BluetoothTransmitter,
        Self::BluetoothOutput,
        Self::InstaPrevue,
        Self::DynamicEq,
        Self::Lfc,
        Self::TactileTransducer,
        Self::TactileChannel,
        Self::GraphicEq,
        Self::HeadphoneEq,
        Self::NeuralX,
        Self::Imax,
        Self::ImaxAudio,
        Self::CinemaEq,
        Self::CenterSpread,
        Self::LoudnessManagement,
        Self::SpeakerVirtualizer,
        Self::Subwoofer,
        Self::FrontHeight,
        Self::AutoFlagDetect,
        Self::DialogLevelAdjust,
        Self::SubwooferLevelAdjust,
    ];

    /// The zone to send [`Toggle::command`] to: the zone of
    /// [`Toggle::Power`], else the main zone.
    #[must_use]
    pub const fn zone(self) -> Zone {
        match self {
            Self::Power(zone) => zone,
            _ => Zone::Main,
        }
    }

    /// Returns true for the Audyssey settings, which a Dirac Live filter
    /// blocks: [`Toggle::DynamicEq`] and [`Toggle::Lfc`].
    #[must_use]
    pub const fn is_audyssey(self) -> bool {
        matches!(self, Self::DynamicEq | Self::Lfc)
    }

    /// The query whose answer gives the value. `None` for the power of the
    /// main zone: [`MAIN_ZONE_POWER_QUERY`](crate::telnet::MAIN_ZONE_POWER_QUERY)
    /// or [`DEVICE_POWER_QUERY`](crate::telnet::DEVICE_POWER_QUERY) asks for
    /// it, and neither is a [`Query`].
    /// [`Toggle::Subwoofer`] gives `PSSWR ?`; receivers that use `CVSW`
    /// report the value in the `CV?` answer ([`Query::ChannelVolume`]).
    #[must_use]
    pub const fn query(self) -> Option<Query> {
        Some(match self {
            Self::Power(Zone::Main) => return None,
            Self::Power(Zone::Zone2) => Query::Zone2Power,
            Self::Power(Zone::Zone3) => Query::Zone3Power,
            Self::SetupMenu => Query::Menu,
            Self::SpeakerPreset => Query::SpeakerPreset,
            Self::BluetoothTransmitter | Self::BluetoothOutput => Query::BluetoothTransmitter,
            Self::InstaPrevue => Query::InstaPrevue,
            Self::DynamicEq => Query::DynamicEq,
            Self::Lfc => Query::Lfc,
            Self::TactileTransducer => Query::TactileTransducer,
            Self::TactileChannel => Query::TactileChannel,
            Self::GraphicEq => Query::GraphicEq,
            Self::HeadphoneEq => Query::HeadphoneEq,
            Self::NeuralX => Query::NeuralX,
            Self::Imax => Query::Imax,
            Self::ImaxAudio => Query::ImaxAudio,
            Self::CinemaEq => Query::CinemaEq,
            Self::CenterSpread => Query::CenterSpread,
            Self::LoudnessManagement => Query::LoudnessManagement,
            Self::SpeakerVirtualizer => Query::SpeakerVirtualizer,
            Self::Subwoofer => Query::Subwoofer,
            Self::FrontHeight => Query::FrontHeight,
            Self::AutoFlagDetect => Query::AutoFlagDetect,
            Self::DialogLevelAdjust => Query::DialogLevel,
            Self::SubwooferLevelAdjust => Query::SubwooferLevel,
        })
    }

    /// The command that switches the setting to the other value than the
    /// one in `state`. `None` if the state does not know the value, except
    /// for [`Toggle::SetupMenu`], which opens the menu then.
    #[must_use]
    pub fn command(self, state: &State) -> Option<Command<'static>> {
        let device = state.device();
        let sound = &device.sound_settings;
        let device_setting = |value| Command::SetDeviceSetting(value);
        let sound_setting = |value| Command::SetSoundSetting(value);
        let flip = |value: Option<bool>, make: fn(bool) -> SoundSettingValue| {
            value.map(|on| sound_setting(make(!on)))
        };
        Some(match self {
            Self::Power(zone) => match state.zone(zone).power? {
                Power::On => Command::PowerStandby,
                Power::Standby | Power::Off => Command::PowerOn,
            },
            Self::SetupMenu => Command::SetupMenu(!device.settings_menu.unwrap_or(false)),
            Self::SpeakerPreset => sound_setting(SoundSettingValue::SpeakerPreset(
                match device.speaker_preset? {
                    SpeakerPreset::One => SpeakerPreset::Two,
                    SpeakerPreset::Two => SpeakerPreset::One,
                },
            )),
            Self::BluetoothTransmitter => device_setting(DeviceSettingValue::BluetoothTransmitter(
                !device.bluetooth_transmitter?,
            )),
            Self::BluetoothOutput => device_setting(DeviceSettingValue::BluetoothOutput(
                match device.bluetooth_output? {
                    BluetoothOutputMode::BluetoothAndSpeakers => BluetoothOutputMode::BluetoothOnly,
                    BluetoothOutputMode::BluetoothOnly => BluetoothOutputMode::BluetoothAndSpeakers,
                },
            )),
            Self::InstaPrevue => Command::InstaPrevue(!device.insta_prevue?),
            Self::DynamicEq => Command::DynamicEq(!device.dynamic_eq?),
            Self::Lfc => Command::Lfc(!device.lfc?),
            Self::TactileTransducer => flip(
                sound.tactile_transducer,
                SoundSettingValue::TactileTransducer,
            )?,
            Self::TactileChannel => flip(sound.tactile_channel, SoundSettingValue::TactileChannel)?,
            Self::GraphicEq => flip(sound.graphic_eq, SoundSettingValue::GraphicEq)?,
            Self::HeadphoneEq => flip(sound.headphone_eq, SoundSettingValue::HeadphoneEq)?,
            Self::NeuralX => flip(sound.neural_x, SoundSettingValue::NeuralX)?,
            Self::Imax => sound_setting(SoundSettingValue::Imax(match sound.imax? {
                ImaxMode::Off => ImaxMode::Auto,
                ImaxMode::Auto | ImaxMode::On => ImaxMode::Off,
            })),
            Self::ImaxAudio => {
                sound_setting(SoundSettingValue::ImaxAudio(match sound.imax_audio? {
                    ImaxAudio::Auto => ImaxAudio::Manual,
                    ImaxAudio::Manual => ImaxAudio::Auto,
                }))
            }
            Self::CinemaEq => flip(sound.cinema_eq, SoundSettingValue::CinemaEq)?,
            Self::CenterSpread => flip(sound.center_spread, SoundSettingValue::CenterSpread)?,
            Self::LoudnessManagement => flip(
                sound.loudness_management,
                SoundSettingValue::LoudnessManagement,
            )?,
            Self::SpeakerVirtualizer => flip(
                sound.speaker_virtualizer,
                SoundSettingValue::SpeakerVirtualizer,
            )?,
            Self::Subwoofer => sound_setting(sound.subwoofer_value(!sound.subwoofer?)),
            Self::FrontHeight => flip(sound.front_height, SoundSettingValue::FrontHeight)?,
            Self::AutoFlagDetect => {
                flip(sound.auto_flag_detect, SoundSettingValue::AutoFlagDetect)?
            }
            Self::DialogLevelAdjust => flip(
                sound.dialog_level_adjust,
                SoundSettingValue::DialogLevelAdjust,
            )?,
            Self::SubwooferLevelAdjust => flip(
                sound.subwoofer_level_adjust,
                SoundSettingValue::SubwooferLevelAdjust,
            )?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Brand;
    use crate::telnet::{Message, query_for_command};

    /// The line of the toggle command, or `None` if the state does not know
    /// the value.
    fn line(toggle: Toggle, state: &State) -> Option<String> {
        let mut out = String::new();
        toggle
            .command(state)?
            .write_line(Brand::Denon, toggle.zone(), &mut out)
            .unwrap();
        Some(out.trim_end().to_owned())
    }

    fn apply(state: &mut State, line: &str) {
        let applied = state.apply_message(&Message::parse(line).unwrap());
        assert!(applied.is_some(), "{line}");
    }

    /// For each toggle but IMAX: the value that the receiver reports, and
    /// the line of the toggle. IMAX has its own test.
    const CASES: [(Toggle, &str, &str); 25] = [
        (Toggle::Power(Zone::Main), "ZMON", "ZMOFF"),
        (Toggle::Power(Zone::Zone2), "Z2OFF", "Z2ON"),
        (Toggle::Power(Zone::Zone3), "Z3ON", "Z3OFF"),
        (Toggle::SetupMenu, "MNMEN OFF", "MNMEN ON"),
        (Toggle::SpeakerPreset, "SPPR 1", "SPPR 2"),
        (Toggle::BluetoothTransmitter, "BTTX ON", "BTTX OFF"),
        (Toggle::BluetoothOutput, "BTTX SP", "BTTX BT"),
        (Toggle::InstaPrevue, "MNPRV ON", "MNPRV OFF"),
        (Toggle::DynamicEq, "PSDYNEQ OFF", "PSDYNEQ ON"),
        (Toggle::Lfc, "PSLFC ON", "PSLFC OFF"),
        (Toggle::TactileTransducer, "SSTTR ON", "SSTTR OFF"),
        (Toggle::TactileChannel, "CVTTR ON", "CVTTR OFF"),
        (Toggle::GraphicEq, "PSGEQ OFF", "PSGEQ ON"),
        (Toggle::HeadphoneEq, "PSHEQ ON", "PSHEQ OFF"),
        (Toggle::NeuralX, "PSNEURAL ON", "PSNEURAL OFF"),
        (Toggle::ImaxAudio, "PSIMAXAUD AUTO", "PSIMAXAUD MANUAL"),
        (Toggle::CinemaEq, "PSCINEMA EQ.OFF", "PSCINEMA EQ.ON"),
        (Toggle::CenterSpread, "PSCES ON", "PSCES OFF"),
        (Toggle::LoudnessManagement, "PSLOM OFF", "PSLOM ON"),
        (Toggle::SpeakerVirtualizer, "PSSPV ON", "PSSPV OFF"),
        (Toggle::Subwoofer, "PSSWR ON", "PSSWR OFF"),
        (Toggle::FrontHeight, "PSFH:ON", "PSFH:OFF"),
        (Toggle::AutoFlagDetect, "PSAFD ON", "PSAFD OFF"),
        (Toggle::DialogLevelAdjust, "PSDIL ON", "PSDIL OFF"),
        (Toggle::SubwooferLevelAdjust, "PSSWL OFF", "PSSWL ON"),
    ];

    #[test]
    fn the_subwoofer_toggle_uses_the_reported_form() {
        let mut state = State::new(false);
        apply(&mut state, "CVSW OFF");
        assert_eq!(line(Toggle::Subwoofer, &state).as_deref(), Some("CVSW ON"));
    }

    #[test]
    fn each_toggle_sends_the_other_value_and_needs_a_known_value_but_the_menu() {
        let mut covered: Vec<_> = CASES.iter().map(|case| case.0).collect();
        covered.push(Toggle::Imax);
        assert!(Toggle::ALL.iter().all(|toggle| covered.contains(toggle)));
        assert_eq!(covered.len(), Toggle::ALL.len());
        for (toggle, reported, expected) in CASES {
            let mut state = State::new(false);
            let unknown = (toggle == Toggle::SetupMenu).then_some("MNMEN ON");
            assert_eq!(line(toggle, &state).as_deref(), unknown, "{toggle:?}");
            apply(&mut state, reported);
            assert_eq!(
                line(toggle, &state).as_deref(),
                Some(expected),
                "{toggle:?}"
            );
            // The toggle command, applied as an answer, switches back.
            let command = toggle.command(&state).unwrap();
            let applied = state.apply_command(Brand::Denon, toggle.zone(), &command);
            assert!(applied.is_some(), "{toggle:?}");
            assert_eq!(
                line(toggle, &state).as_deref(),
                Some(reported),
                "{toggle:?}"
            );
        }
    }

    #[test]
    fn the_query_of_a_toggle_asks_for_the_value_that_its_command_sets() {
        let imax = (Toggle::Imax, "PSIMAX ON", "PSIMAX OFF");
        for (toggle, _, line) in CASES.into_iter().chain([imax]) {
            if toggle == Toggle::Power(Zone::Main) {
                assert_eq!(toggle.query(), None);
            } else {
                assert_eq!(query_for_command(line), toggle.query(), "{toggle:?}");
            }
        }
    }

    #[test]
    fn imax_off_goes_to_auto() {
        let mut state = State::new(false);
        assert_eq!(line(Toggle::Imax, &state), None);
        apply(&mut state, "PSIMAX ON");
        assert_eq!(line(Toggle::Imax, &state).as_deref(), Some("PSIMAX OFF"));
        apply(&mut state, "PSIMAX OFF");
        assert_eq!(line(Toggle::Imax, &state).as_deref(), Some("PSIMAX AUTO"));
        let command = Toggle::Imax.command(&state).unwrap();
        assert!(
            state
                .apply_command(Brand::Denon, Zone::Main, &command)
                .is_some()
        );
        assert_eq!(line(Toggle::Imax, &state).as_deref(), Some("PSIMAX OFF"));
    }

    #[test]
    fn only_dynamic_eq_and_lfc_are_audyssey() {
        let audyssey: Vec<_> = Toggle::ALL.iter().filter(|t| t.is_audyssey()).collect();
        assert_eq!(audyssey, [&Toggle::DynamicEq, &Toggle::Lfc]);
    }

    #[test]
    fn the_zone_is_the_main_zone_except_for_power() {
        assert_eq!(Toggle::Power(Zone::Zone3).zone(), Zone::Zone3);
        assert_eq!(Toggle::GraphicEq.zone(), Zone::Main);
    }
}
