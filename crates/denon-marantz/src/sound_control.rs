//! Typed control of the sound settings.

use denon_marantz_proto::telnet::Command;
use denon_marantz_proto::{
    AudioRestorer, AudysseyDsx, Auro3dMode, AuroMatic3dPreset, BALANCE_QUERY, CenterWidthName,
    Channel, ChannelLevel, ChannelVolumeCommand, DacFilter, DialogEnhancerLevel, Drc,
    DynamicCompression, EffectSpeakerSelection, FrontSpeakers, ImaxAudio, ImaxMode,
    ImaxSubwooferOutput, InputMode, LFE_EXTERNAL_INPUT_QUERY, Mdax, PliizHeightGain, ProLogicMode,
    RoomSize, SoundSettingValue, SoundSettings, SoundStep, SpeakerPreset, SurroundBackMode,
    SurroundLevelCompensation, Zone,
};

use crate::avr::Avr;
use crate::error::Error;

/// Controls the sound settings of a receiver. Get it from [`Avr::sound`].
///
/// A receiver only has the settings that fit its model, see
/// [`SoundSettingValue`]. A receiver can ignore a setting that does not apply,
/// for example one that a sound mode or a Dirac Live filter turns off. It sends no error then, so
/// the state keeps the old value.
///
/// Each method returns when the command is sent, as [`Avr::send`] does.
/// The new value comes as an event and changes the state. Each method returns
/// the errors of [`Avr::send`]. A number that the receiver does not accept
/// gives [`Error::NumberOutOfRange`], and nothing is sent. When the receiver
/// lists a range in its device information ([`Info::ranges`](crate::Info::ranges)),
/// that range and its step are used.
///
/// The Auro settings (the Auro-3D mode, and the Auro-Matic preset and
/// strength) give [`Error::AuroBlockedBySoundMode`], and send nothing, when
/// the state shows a known sound mode other than Auro-3D and Auro 2D
/// Surround. A receiver whose device information does not offer the
/// Auro-Matic preset is not checked. See
/// [`Feature::Auro`](crate::Feature::Auro). After a new sound mode is
/// selected, wait until the state shows it before you call these setters.
#[derive(Debug, Clone, Copy)]
pub struct SoundControl<'a> {
    avr: &'a Avr,
}

/// Defines the methods that raise and lower a setting by one step.
macro_rules! steps {
    ($( $up:ident, $down:ident => $step:ident, $what:literal; )+) => {
        $(
            #[doc = concat!(
                "Raises ", $what, " by one step. Which receivers have it: see [`SoundSettingValue::",
                stringify!($step), "`].\n\n# Errors\n\nSee [`SoundControl`]."
            )]
            pub async fn $up(&self) -> Result<(), Error> {
                self.send(SoundSettingValue::StepUp(SoundStep::$step)).await
            }

            #[doc = concat!(
                "Lowers ", $what, " by one step. Which receivers have it: see [`SoundSettingValue::",
                stringify!($step), "`].\n\n# Errors\n\nSee [`SoundControl`]."
            )]
            pub async fn $down(&self) -> Result<(), Error> {
                self.send(SoundSettingValue::StepDown(SoundStep::$step)).await
            }
        )+
    };
}

/// Defines a method for each setting that has one value.
macro_rules! setters {
    ($( $name:ident($ty:ty) => $variant:ident, $what:literal; )+) => {
        $(
            #[doc = concat!(
                "Sets ", $what, ". Which receivers have it: see [`SoundSettingValue::",
                stringify!($variant), "`].\n\n# Errors\n\nSee [`SoundControl`]."
            )]
            pub async fn $name(&self, value: $ty) -> Result<(), Error> {
                self.send(SoundSettingValue::$variant(value)).await
            }
        )+
    };
}

impl<'a> SoundControl<'a> {
    pub(crate) const fn new(avr: &'a Avr) -> Self {
        Self { avr }
    }

    setters! {
        set_audio_restorer(AudioRestorer) => AudioRestorer, "the audio restorer";
        set_room_size(RoomSize) => RoomSize, "the room size";
        set_surround_level(SurroundLevelCompensation) => SurroundLevel, "the surround level compensation";
        set_dialog_enhancer(DialogEnhancerLevel) => DialogEnhancer, "the dialog enhancer";
        set_drc(Drc) => Drc, "the dynamic range compression";
        set_auro_3d_mode(Auro3dMode) => Auro3dMode, "the Auro-3D mode";
        set_auro_matic_preset(AuroMatic3dPreset) => AuroMaticPreset, "the Auro-Matic preset";
        set_auro_matic_strength(u8) => AuroMaticStrength, "the Auro-Matic strength, from 0 to 16. Some receivers take 0 to 15, others 1 to 16";
        set_effect_speakers(EffectSpeakerSelection) => EffectSpeakers, "the speakers for the effect channels";
        set_dac_filter(DacFilter) => DacFilter, "the DAC filter";
        set_imax(ImaxMode) => Imax, "the IMAX mode";
        set_imax_audio(ImaxAudio) => ImaxAudio, "the IMAX audio settings";
        set_imax_subwoofer_output(ImaxSubwooferOutput) => ImaxSubwooferOutput, "the IMAX subwoofer output";
        set_imax_subwoofer_mode(bool) => ImaxSubwooferMode, "the IMAX subwoofer mode on (`true`) or off (`false`)";
        set_imax_high_pass(u16) => ImaxHighPass, "the IMAX high pass filter in Hz: 40, 60, 70, 80, 90, 100, 110, 120, 150, 180, 200 or 250";
        set_imax_low_pass(u16) => ImaxLowPass, "the IMAX low pass filter in Hz: 70, 80, 90, 100, 110, 120, 150, 180, 200 or 250";
        set_subwoofer_level_adjust(bool) => SubwooferLevelAdjust, "subwoofer level adjust on (`true`) or off (`false`). The subwoofer levels apply only when it is on";
        set_lfe_level(u8) => LfeLevel, "the LFE level as dB below 0 dB, from 0 to 10";
        set_center_level(ChannelLevel) => CenterLevel, "the level of the center speaker";
        set_center_spread(bool) => CenterSpread, "center spread on (`true`) or off (`false`)";
        set_loudness_management(bool) => LoudnessManagement, "loudness management on (`true`) or off (`false`)";
        set_speaker_virtualizer(bool) => SpeakerVirtualizer, "the speaker virtualizer on (`true`) or off (`false`)";
        set_front_speakers(FrontSpeakers) => FrontSpeakers, "the front speaker output";
        set_speaker_preset(SpeakerPreset) => SpeakerPreset, "the speaker preset";
        set_effect(bool) => Effect, "the effect on (`true`) or off (`false`)";
        set_effect_level(u8) => EffectLevel, "the effect level, from 1 to 15";
        set_center_image(u8) => CenterImage, "the center image in tenths, from 0 to 10 (0.0 to 1.0)";
        set_center_gain(u8) => CenterGain, "the center gain in tenths, from 0 to 10 (0.0 to 1.0)";
        set_tactile_transducer(bool) => TactileTransducer, "the tactile transducer on (`true`) or off (`false`)";
        set_tactile_low_pass(u16) => TactileLowPass, "the low pass filter of the tactile transducer in Hz: 40, 60, 80, 90, 100, 110, 120, 150, 180, 200 or 250";
        set_graphic_eq(bool) => GraphicEq, "the graphic EQ on (`true`) or off (`false`)";
        set_headphone_eq(bool) => HeadphoneEq, "the headphone EQ on (`true`) or off (`false`)";
        set_cinema_eq(bool) => CinemaEq, "the cinema EQ on (`true`) or off (`false`)";
        set_neural_x(bool) => NeuralX, "Neural:X on (`true`) or off (`false`)";
        set_panorama(bool) => Panorama, "panorama on (`true`) or off (`false`)";
        set_dimension(u8) => Dimension, "the dimension, from 0 to 6";
        set_bass_sync(u8) => BassSync, "the bass sync, from 0 to 16";
        set_dialog_control(u8) => DialogControl, "the dialog control in dB, from 0 to 6";
        set_delay_time(u16) => DelayTime, "the delay time in ms: 0 to 60 in steps of 3, then 70 to 300 in steps of 10";
        set_audio_delay(u16) => AudioDelay, "the audio delay in ms, from 0 to 500";
        set_lfe_external_input(u8) => LfeExternalInput, "the LFE level of a 7.1 channel input in dB: 0, 5, 10 or 15";
        set_balance(i8) => Balance, "the balance, from -12 (left) to +12 (right)";
        set_dialog_level_adjust(bool) => DialogLevelAdjust, "Dialog Level Adjust on (`true`) or off (`false`)";
        set_dialog_level(i8) => DialogLevel, "the dialog level in dB, from -12 to +12";
        set_audyssey_dsx(AudysseyDsx) => AudysseyDsx, "Audyssey DSX";
        set_stage_width(i8) => StageWidth, "the stage width of Audyssey DSX in dB, from -10 to +10";
        set_stage_height(i8) => StageHeight, "the stage height of Audyssey DSX in dB, from -10 to +10";
        set_height_gain(PliizHeightGain) => HeightGain, "the height gain of Dolby `PLIIz`";
        set_pro_logic_mode(ProLogicMode) => ProLogicMode, "the mode of Dolby `PLII`, `PLIIx`, `PLIIz` and DTS Neo";
        set_surround_back_mode(SurroundBackMode) => SurroundBackMode, "the mode of the surround back speakers";
        set_front_height(bool) => FrontHeight, "the front height output on (`true`) or off (`false`)";
        set_dynamic_compression(DynamicCompression) => DynamicCompression, "the dynamic compression (D.COMP)";
        set_auto_flag_detect(bool) => AutoFlagDetect, "the auto flag detect mode (AFDM) on (`true`) or off (`false`)";
    }

    /// Sets MDAX. Which receivers have it: see [`SoundSettingValue::Mdax`].
    /// Medium is sent as `PSMDAX MID`, or as `PSMDAX MED` when the receiver
    /// reported it that way, see [`SoundSettings::mdax_value`].
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_mdax(&self, value: Mdax) -> Result<(), Error> {
        let value = self.sound_settings(|s| s.mdax_value(value));
        self.send(value).await
    }

    /// Turns the subwoofer on (`true`) or off (`false`). Which receivers have
    /// it: see [`SoundSettingValue::Subwoofer`]. It sends `CVSW` when the
    /// receiver reported that form, see [`SoundSettingValue::SubwooferCv`].
    /// Such receivers report the subwoofer in the `CV?` answer (Sound group).
    /// When the receiver does not answer `PSSWR ?`, the connection asks `CV?`
    /// to learn the form, see
    /// [`TelnetConfig::query_groups`](crate::TelnetConfig::query_groups).
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_subwoofer(&self, on: bool) -> Result<(), Error> {
        let value = self.sound_settings(|s| s.subwoofer_value(on));
        self.send(value).await
    }

    /// Reads the sound settings of the state.
    fn sound_settings<T>(self, read: impl FnOnce(&SoundSettings) -> T) -> T {
        self.avr
            .with_state(|state| read(&state.device().sound_settings))
    }

    /// Sets the center width, from 0 to 7. Receivers use the name `PSCEN` or
    /// `PSCEW`. The method uses the name that the receiver reported. Before
    /// the receiver has reported one, it sends both names and the receiver
    /// drops the one it does not know.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_center_width(&self, value: u8) -> Result<(), Error> {
        self.center_width(
            SoundSettingValue::CenterWidth(value),
            SoundSettingValue::CenterWidthCew(value),
        )
        .await
    }

    /// Raises the center width by one step. The names are as in
    /// [`SoundControl::set_center_width`].
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn center_width_up(&self) -> Result<(), Error> {
        self.center_width(
            SoundSettingValue::StepUp(SoundStep::CenterWidth),
            SoundSettingValue::StepUp(SoundStep::CenterWidthCew),
        )
        .await
    }

    /// Lowers the center width by one step. The names are as in
    /// [`SoundControl::set_center_width`].
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn center_width_down(&self) -> Result<(), Error> {
        self.center_width(
            SoundSettingValue::StepDown(SoundStep::CenterWidth),
            SoundSettingValue::StepDown(SoundStep::CenterWidthCew),
        )
        .await
    }

    /// Sets the level of subwoofer 1 to 4.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NumberOutOfRange`], and sends nothing, if `number` is
    /// not from 1 to 4. See also [`SoundControl`].
    pub async fn set_subwoofer_level(&self, number: u8, level: ChannelLevel) -> Result<(), Error> {
        self.send(SoundSettingValue::SubwooferLevel { number, level })
            .await
    }

    steps! {
        audio_delay_up, audio_delay_down => AudioDelay, "the audio delay";
        delay_time_up, delay_time_down => DelayTime, "the delay time";
        dialog_control_up, dialog_control_down => DialogControl, "the dialog control";
        dimension_up, dimension_down => Dimension, "the dimension";
        lfe_level_up, lfe_level_down => LfeLevel, "the LFE level";
        bass_sync_up, bass_sync_down => BassSync, "the bass sync";
        auro_matic_strength_up, auro_matic_strength_down => AuroMaticStrength, "the Auro-Matic strength";
        center_level_up, center_level_down => CenterLevel, "the level of the center speaker";
        effect_level_up, effect_level_down => EffectLevel, "the effect level";
        center_image_up, center_image_down => CenterImage, "the center image";
        center_gain_up, center_gain_down => CenterGain, "the center gain";
        dialog_level_up, dialog_level_down => DialogLevel, "the dialog level";
        stage_width_up, stage_width_down => StageWidth, "the stage width of Audyssey DSX";
        stage_height_up, stage_height_down => StageHeight, "the stage height of Audyssey DSX";
    }

    /// Raises the level of subwoofer 1 to 4 by one step.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NumberOutOfRange`], and sends nothing, for a number
    /// that is not from 1 to 4. See also [`SoundControl`].
    pub async fn subwoofer_level_up(&self, number: u8) -> Result<(), Error> {
        self.send(SoundSettingValue::StepUp(SoundStep::SubwooferLevel(number)))
            .await
    }

    /// Lowers the level of subwoofer 1 to 4 by one step.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NumberOutOfRange`], and sends nothing, for a number
    /// that is not from 1 to 4. See also [`SoundControl`].
    pub async fn subwoofer_level_down(&self, number: u8) -> Result<(), Error> {
        self.send(SoundSettingValue::StepDown(SoundStep::SubwooferLevel(
            number,
        )))
        .await
    }

    /// Sets the level of a speaker channel of the main zone. The receiver does
    /// not accept a change while a Dirac ART filter is active. Other Dirac
    /// filters do not stop it. The library does not check the filter: the
    /// command is always sent.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_channel_volume(
        &self,
        channel: Channel,
        level: ChannelLevel,
    ) -> Result<(), Error> {
        self.channel_volume(ChannelVolumeCommand::Set(channel, level))
            .await
    }

    /// Raises the level of a speaker channel of the main zone by 0.5 dB. The
    /// rule of [`SoundControl::set_channel_volume`] for Dirac filters holds
    /// here too.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn channel_volume_up(&self, channel: Channel) -> Result<(), Error> {
        self.channel_volume(ChannelVolumeCommand::Up(channel)).await
    }

    /// Lowers the level of a speaker channel of the main zone by 0.5 dB. The
    /// rule of [`SoundControl::set_channel_volume`] for Dirac filters holds
    /// here too.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn channel_volume_down(&self, channel: Channel) -> Result<(), Error> {
        self.channel_volume(ChannelVolumeCommand::Down(channel))
            .await
    }

    /// Sets the level of all speaker channels of the main zone to 0 dB. This
    /// overwrites all levels at once and cannot be undone by the library.
    /// The receiver does not accept it while a Dirac ART filter is active. Not
    /// tested on a receiver.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn reset_channel_volumes(&self) -> Result<(), Error> {
        self.channel_volume(ChannelVolumeCommand::ResetAll).await
    }

    /// Raises the level of the tactile transducer by one step.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn tactile_level_up(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileLevelUp).await
    }

    /// Lowers the level of the tactile transducer by one step.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn tactile_level_down(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileLevelDown).await
    }

    /// Sets the channel level of the tactile transducer (`CVTTR`). It is not
    /// the same value as the level of [`SoundControl::tactile_level_up`]. The
    /// receiver ignores it while the channel or the transducer is off.
    /// [`Feature::TactileChannel`](crate::Feature::TactileChannel) tells if
    /// the transducer is off before you send.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_tactile_channel_level(&self, level: ChannelLevel) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileChannelLevel(level))
            .await
    }

    /// Turns the channel of the tactile transducer on (`true`) or off
    /// (`false`) (`CVTTR`). It is not the same switch as
    /// [`SoundControl::set_tactile_transducer`]. The receiver ignores it while
    /// the transducer is off.
    /// [`Feature::TactileChannel`](crate::Feature::TactileChannel) tells if
    /// the transducer is off before you send.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_tactile_channel(&self, on: bool) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileChannel(on)).await
    }

    /// Raises the channel level of the tactile transducer by 0.5 dB. The
    /// receiver ignores it while the channel or the transducer is off.
    /// [`Feature::TactileChannel`](crate::Feature::TactileChannel) tells if
    /// the transducer is off before you send.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn tactile_channel_up(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileChannelUp).await
    }

    /// Lowers the channel level of the tactile transducer by 0.5 dB. The
    /// receiver ignores it while the channel or the transducer is off.
    /// [`Feature::TactileChannel`](crate::Feature::TactileChannel) tells if
    /// the transducer is off before you send.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn tactile_channel_down(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::TactileChannelDown).await
    }

    /// Asks for the balance. The answer fills
    /// [`SoundSettings::balance`](denon_marantz_proto::SoundSettings::balance).
    /// Few receivers have a balance, so the connection does not ask for it.
    /// This always uses telnet.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn request_balance(&self) -> Result<(), Error> {
        self.avr.send(Zone::Main, Command::Raw(BALANCE_QUERY)).await
    }

    /// Asks for the LFE level of a 7.1 channel input. The answer fills
    /// [`SoundSettings::lfe_external_input`](denon_marantz_proto::SoundSettings::lfe_external_input).
    /// Receivers answer only with a 7.1 channel input, so the connection does
    /// not ask for it. This always uses telnet.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn request_lfe_external_input(&self) -> Result<(), Error> {
        self.avr
            .send(Zone::Main, Command::Raw(LFE_EXTERNAL_INPUT_QUERY))
            .await
    }

    /// Moves the balance one step to the left. Few receivers have a balance.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn balance_left(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::BalanceLeft).await
    }

    /// Moves the balance one step to the right. Few receivers have a balance.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn balance_right(&self) -> Result<(), Error> {
        self.send(SoundSettingValue::BalanceRight).await
    }

    /// Sets the audio input mode: automatic, or a forced HDMI, digital or
    /// analog input. The receiver reports the mode as an event, and the state
    /// keeps it in `input_mode`.
    ///
    /// # Errors
    ///
    /// See [`SoundControl`].
    pub async fn set_input_mode(&self, mode: InputMode) -> Result<(), Error> {
        self.avr.send(Zone::Main, Command::SetInputMode(mode)).await
    }

    /// Sends the command with the name that the receiver reported, or both.
    async fn center_width(
        &self,
        cen: SoundSettingValue,
        cew: SoundSettingValue,
    ) -> Result<(), Error> {
        match self.sound_settings(|s| s.center_width_name) {
            Some(CenterWidthName::Cen) => self.send(cen).await,
            Some(CenterWidthName::Cew) => self.send(cew).await,
            None => {
                self.send(cen).await?;
                self.send(cew).await
            }
        }
    }

    async fn channel_volume(&self, command: ChannelVolumeCommand) -> Result<(), Error> {
        self.avr
            .send(Zone::Main, Command::SetChannelVolume(command))
            .await
    }

    async fn send(&self, value: SoundSettingValue) -> Result<(), Error> {
        if is_auro(value) {
            self.avr.check_auro_sound_mode()?;
        }
        self.avr
            .send(Zone::Main, Command::SetSoundSetting(value))
            .await
    }
}

/// Returns true if `value` changes one of the Auro settings, see
/// [`Feature::Auro`](crate::Feature::Auro).
const fn is_auro(value: SoundSettingValue) -> bool {
    use SoundSettingValue as S;
    matches!(
        value,
        S::Auro3dMode(_)
            | S::AuroMaticPreset(_)
            | S::AuroMaticStrength(_)
            | S::StepUp(SoundStep::AuroMaticStrength)
            | S::StepDown(SoundStep::AuroMaticStrength)
    )
}

#[cfg(test)]
mod tests {
    use denon_marantz_proto::telnet::{Query, query_for_command};
    use denon_marantz_proto::{Brand, RoomSize};

    use super::*;

    #[test]
    fn is_auro_matches_the_settings_of_the_sound_mode_rule() {
        use SoundSettingValue as S;
        let values = [
            S::Auro3dMode(Auro3dMode::Direct),
            S::AuroMaticPreset(AuroMatic3dPreset::Large),
            S::AuroMaticStrength(5),
            S::StepUp(SoundStep::AuroMaticStrength),
            S::StepDown(SoundStep::AuroMaticStrength),
            S::RoomSize(RoomSize::Small),
            S::EffectLevel(3),
            S::StepUp(SoundStep::EffectLevel),
            S::Dimension(2),
        ];
        for value in values {
            let mut line = String::new();
            Command::SetSoundSetting(value)
                .write_line(Brand::Denon, Zone::Main, &mut line)
                .unwrap();
            let query = query_for_command(line.trim_end_matches('\r')).unwrap();
            let by_sound_mode = query.block_rules().any(|rule| rule.by == Query::SoundMode);
            assert_eq!(is_auro(value), by_sound_mode, "{line}");
        }
    }
}
