//! Names of the settings on the settings pages of the web interface.
//!
//! There is one module for each [`SettingsGroup`]. Use the names with
//! [`SettingsAvailability::setting`](crate::SettingsAvailability::setting).
//! A receiver can have settings that are not here, and not all of these.
//! [`SettingsAvailability::item`](crate::SettingsAvailability::item) finds any name.

use crate::settings_availability::{SettingName, SettingsGroup};

/// Defines a module with a constant for each name of a group.
macro_rules! group {
    ($(#[$meta:meta])* $module:ident, $group:ident { $( $const:ident = $name:literal; )+ }) => {
        $(#[$meta])*
        pub mod $module {
            use super::{SettingName, SettingsGroup};
            $(
                #[doc = concat!("`", $name, "`.")]
                pub const $const: SettingName = SettingName::new(SettingsGroup::$group, $name);
            )+

            /// All names of the group, in the order of the page.
            pub const ALL: &[SettingName] = &[$($const),+];
        }
    };
}

group! {
    /// Names of the audio settings, [`SettingsGroup::Audio`].
    audio, Audio {
        CENTER_LEVEL_ADJUST = "CenterLevelAdjust";
        SUBWOOFER_LEVEL_ADJUST = "SubwooferLevelAdjust";
        BASS_SYNC = "BassSync";
        SURROUND_PARAMETER = "SurroundParameter";
        RESTORER = "Restorer";
        AUDIO_DELAY = "AudioDelay";
        VOLUME = "Volume";
        BILINGUAL_MODE = "BilingualMode";
        AUDYSSEY = "Audyssey";
        DIRAC_LIVE = "DiracLive";
        GRAPHIC_EQ = "GraphicEQ";
        DAC_FILTER = "DACFilter";
    }
}

group! {
    /// Names of the video settings, [`SettingsGroup::Video`].
    video, Video {
        PICTURE_ADJUST = "PictureAdjust";
        HDMI_SETUP = "HDMISetup";
        OUTPUT_SETTINGS = "OutputSettings";
        COMPONENT_VIDEO = "ComponentVideo";
        ANALOG_VIDEO_OUT = "AnalogVideoOut";
        HDMI_SCALER = "HDMIScaler";
        ON_SCREEN_DISPLAY = "OnScreenDisplay";
        SCREEN_SAVER = "ScreenSaver";
        FOUR_K_SIGNAL_FORMAT = "FourKSignalFormat";
        FOUR_K_EIGHT_K_SIGNAL_FORMAT = "FourKEightKSignalFormat";
        FOUR_K_EIGHT_K_SIGNAL_FORMAT_PER_INPUT = "FourKEightKSignalFormatPerInput";
        HDCP_SETUP = "HDCPSetup";
        TV_FORMAT = "TVFormat";
    }
}

group! {
    /// Names of the input settings, [`SettingsGroup::Inputs`].
    inputs, Inputs {
        INPUT_ASSIGN = "InputAssign";
        SOURCE_RENAME = "SourceRename";
        HIDE_SOURCE = "HideSource";
        SOURCE_LEVEL = "SourceLevel";
        INPUT_SELECT = "InputSelect";
    }
}

group! {
    /// Names of the speaker settings, [`SettingsGroup::Speakers`].
    speakers, Speakers {
        AMP_ASSIGN = "AmpAssign";
        SPEAKER_CONFIG = "SpeakerConfig";
        SUBWOOFER = "Subwoofer";
        DISTANCES = "Distances";
        LEVELS = "Levels";
        CROSSOVERS = "Crossovers";
        BASS = "Bass";
        XLR_OUTPUT_ASSIGN = "XLROutputAssign";
        FRONT_SPEAKER = "FrontSpeaker";
        TWO_CH_PLAYBACK = "TwoChPlayback";
        TACTILE_TRANSDUCER = "TactileTransducer";
        SPEAKER_PRESET = "SpeakerPreset";
        DIRAC_LIVE_SETUP = "DiracLiveSetup";
        DIRAC_LIVE_SETUP_RC = "DiracLiveSetupRC";
        SPEAKER_LAYOUT = "SpeakerLayout";
        ADVANCED_SETUP = "AdvancedSetup";
        SUBWOOFER_OUTPUT = "SubwooferOutput";
        LPF_FOR_LFE = "LPFforLFE";
        LFE_DISTRIBUTION = "LFEDistribution";
        WIRELESS_SPEAKER_SETUP = "WirelessSpeakerSetup";
    }
}

group! {
    /// Names of the network settings, [`SettingsGroup::Network`].
    network, Network {
        INFORMATION = "Information";
        CONNECTION = "Connection";
        SETTINGS = "Settings";
        NETWORK_CONTROL = "NetworkControl";
        FRIENDLY_NAME = "FriendlyName";
        DIAGNOSTICS = "Diagnostics";
        AIRPLAY = "AirPlay";
        SPOTIFY_CONNECT = "SpotifyConnect";
        ROON_READY = "RoonReady";
        TIDAL_CONNECT = "TidalConnect";
        QOBUZ_CONNECT = "QobuzConnect";
        CRESTRON_CONNECTED = "CrestronConnected";
    }
}

group! {
    /// Names of the general settings, [`SettingsGroup::General`].
    general, General {
        LANGUAGE = "Language";
        OWNER_MANUAL = "OwnerManual";
        ECO = "ECO";
        ZONE2_SETUP = "ZONE2Setup";
        ZONE3_SETUP = "ZONE3Setup";
        ZONE_RENAME = "ZONERename";
        QUICK_SELECT_NAMES = "QuickSelectNames";
        QUICK_SELECT_OPTIONS = "QuickSelectOptions";
        TRIGGER_OUT1 = "TriggerOut1";
        TRIGGER_OUT2 = "TriggerOut2";
        TRIGGER_OUT3 = "TriggerOut3";
        AUTO_STANDBY = "AutoStandby";
        FRONT_DISPLAY = "FrontDisplay";
        FRONT_PANEL = "FrontPanel";
        FIRMWARE = "Firmware";
        INFORMATION = "Information";
        REMOTE_ID = "RemoteID";
        USAGE_DATA = "UsageData";
        SETUP_LOCK = "SetupLock";
        SAVE_LOAD = "SaveLoad";
        RESET = "Reset";
    }
}

group! {
    /// Names of the options, [`SettingsGroup::Option`].
    option, Option {
        BALANCE = "Balance";
        SUBWOOFER = "Subwoofer";
        BLUETOOTH_TRANSMITTER = "BluetoothTransmitter";
        SPEAKER_PRESET = "SpeakerPreset";
        AUDIO_DELAY = "AudioDelay";
        TACTILE_TRANSDUCER = "TactileTransducer";
        DIRAC_LIVE = "DiracLive";
        DIALOG_ENHANCER = "DialogEnhancer";
        CHANNEL_LEVEL_ADJUST = "ChannelLevelAdjust";
        TONE = "Tone";
        VIDEO_SELECT = "VideoSelect";
        ALL_ZONE_SELECT = "AllZoneSelect";
        CHANNEL_LEVEL_MONITORING = "ChannelLevelMonitoring";
    }
}

group! {
    /// Names of the surround parameters, [`SettingsGroup::SurroundParameters`].
    surround_parameters, SurroundParameters {
        CINEMA_EQ = "CinemaEQ";
        LOUDNESS_MANAGEMENT = "LoudnessManagement";
        DYNAMIC_COMPRESSION = "DynamicCompression";
        DIALOG_CONTROL = "DialogControl";
        LOW_FREQUENCY_EFFECTS = "LowFrequencyEffects";
        CENTER_SPREAD = "CenterSpread";
        SPEAKER_VIRTUALIZER = "SpeakerVirtualizer";
        DTS_NEURAL_X = "DTSNeuralX";
        IMAX = "IMAX";
        IMAX_AUDIO_SETTINGS = "IMAXAudioSettings";
        HIGH_PASS_FILTER = "HighPassFilter";
        LOW_PASS_FILTER = "LowPassFilter";
        SUBWOOFER_MODE = "SubwooferMode";
        SUBWOOFER_OUTPUT = "SubwooferOutput";
        CENTER_IMAGE = "CenterImage";
        PANORAMA = "Panorama";
        DIMENSION = "Dimension";
        CENTER_WIDTH = "CenterWidth";
        AUROMATIC_3D_PRESET = "AuroMatic3DPreset";
        AURO_3D_PRESET_LIST_MOVIE = "Auro3DPresetListMovie";
        AUROMATIC_3D_STRENGTH = "AuroMatic3DStrenght";
        AURO_3D_MODE = "Auro3DMode";
        DELAY_TIME = "DelayTime";
        EFFECT_LEVEL = "EffectLevel";
        ROOM_SIZE = "RoomSize";
        SPEAKER_SELECT = "SpeakerSelect";
        SUBWOOFER = "Subwoofer";
        CHANNEL_EXPANDER = "ChannelExpander";
    }
}

group! {
    /// Names of the HDMI setup, [`SettingsGroup::HdmiSetup`].
    hdmi_setup, HdmiSetup {
        HDMI_AUDIO_OUT = "HDMIAudioOut";
        VERTICAL_STRETCH = "VerticalStretch";
        HDMI_PASS_THROUGH = "HDMIPassThrough";
        PASS_THROUGH_SOURCE = "PassThroughSource";
        RC_SELECT = "RCSelect";
        HDMI_CONTROL = "HDMIControl";
        ARC = "ARC";
        TV_AUDIO_SWITCHING = "TVAudioSwitching";
        POWER_OFF_CONTROL = "PowerOffControl";
        POWER_SAVING = "PowerSaving";
        SMART_MENU = "SmartMenu";
    }
}

group! {
    /// Names of the video output settings, [`SettingsGroup::OutputSettings`].
    output_settings, OutputSettings {
        HDMI_VIDEO_OUTPUT = "HDMIVideoOutput";
        VIDEO_MODE = "VideoMode";
        HDMI_UPSCALER = "HDMIUpscaler";
        VIDEO_CONVERSION = "VideoConversion";
        IP_SCALER = "IpScaler";
        RESOLUTION_ANALOG = "ResolutionAnalog";
        RESOLUTION_HDMI = "ResolutionHDMI";
        RESOLUTION = "Resolution";
        SHARPNESS = "Sharpness";
        PROGRESSIVE_MODE = "ProgressiveMode";
        ASPECT_RATIO = "AspectRatio";
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GroupAvailability;

    #[test]
    fn names_are_on_the_pages() {
        let pages: [(&[SettingName], &[u8]); 10] = [
            (
                audio::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-audio.xml"),
            ),
            (
                video::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-video.xml"),
            ),
            (
                inputs::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-inputs.xml"),
            ),
            (
                speakers::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-speakers.xml"),
            ),
            (
                network::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-network.xml"),
            ),
            (
                general::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-general.xml"),
            ),
            (
                option::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-availability-option.xml"),
            ),
            (
                surround_parameters::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-details-surround.xml"),
            ),
            (
                hdmi_setup::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-details-hdmi-setup.xml"),
            ),
            (
                output_settings::ALL,
                include_bytes!("../tests/data/xml/AVC-A10H-web-details-output.xml"),
            ),
        ];
        for (names, body) in pages {
            // Each item that the page gives has a name here, and each name is
            // an element of the page. An item without a known number is not
            // read, so it is not in the items.
            let group = GroupAvailability::parse(names[0].group(), body).unwrap();
            assert!(names.iter().all(|name| name.group() == group.group));
            for item in &group.items {
                assert!(
                    names.iter().any(|name| name.name() == item.name),
                    "{}",
                    item.name
                );
            }
            let text = std::str::from_utf8(body).unwrap();
            for name in names {
                let name = name.name();
                assert!(
                    [">", " ", "/"]
                        .iter()
                        .any(|end| text.contains(&format!("<{name}{end}"))),
                    "{name}"
                );
            }
        }
    }
}
