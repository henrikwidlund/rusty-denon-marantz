//! Sans-IO protocol for Denon and Marantz AV receivers.

#![cfg_attr(docsrs, feature(doc_cfg))]

#[macro_use]
mod macros;

mod brand;
mod capabilities;
mod channel;
mod containment;
mod device_description;
mod device_info;
mod device_settings;
mod effects;
mod error;
mod general_menu;
mod input_pages;
mod network_audio;
mod now_playing;
mod picture;
mod reading;
mod remote_key;
#[cfg(feature = "serde")]
mod serde_text;
mod settings_availability;
mod shared;
mod signal;
mod signal_pages;
mod sleep;
mod sorted;
mod sound_mode;
mod sound_settings;
mod speaker_extras;
mod speaker_setup;
mod speaker_tables;
mod spec;
mod state;
mod system_settings;
mod text;
mod toggle;
mod tone;
mod tuner;
mod values;
mod video;
mod video_menu;
mod volume;
mod xml;
mod zone_settings;

/// Most sources that a list or a page keeps. A receiver has less than 40, and
/// a source that comes after this is ignored.
pub(crate) const MAX_SOURCES: usize = 64;

/// Port of the web interface, with plain HTTP.
pub const WEB_INTERFACE_PORT: u16 = 11080;

/// Port of the web interface on receivers that use HTTPS for it.
pub const WEB_INTERFACE_HTTPS_PORT: u16 = 10443;

pub mod appcommand;
pub mod setting_names;
mod sound_mode_list;
mod source;
mod source_list;
pub mod status_page;
pub mod telnet;
pub mod zone;

pub use brand::Brand;
pub use capabilities::{DeviceFeature, DeviceFeatures, DeviceRanges, ValueRange, ZoneRanges};
pub use channel::{Channel, ChannelLevel, ChannelVolumeCommand, Subwoofer};
pub use containment::ContainmentAmount;
pub use device_description::DeviceDescription;
pub use device_info::{
    DEVICE_INFO_PATH, DeviceInfo, ListedQueries, ListedQuery, TunerBands, TunerInfo,
    is_avr_x_model, is_old_model_page,
};
pub use device_settings::{DeviceSettingValue, bluetooth_level_db};
pub use effects::{BLOCK_RULES, BlockRule};
pub use error::{Argument, Error};
pub use general_menu::{
    GeneralPage, GeneralPart, GeneralSettings, Language, TriggerAssignment, TriggerItem,
    TriggerItemKind,
};
pub use input_pages::{
    INPUT_ASSIGN_PATH, InputAssignment, SOURCE_LEVELS_PATH, SOURCE_NAMES_PATH, SourceLevels,
    SourceNameEntry, SourceNames, source_for_index,
};
pub use network_audio::{NetworkAudioCommand, RepeatMode};
pub use now_playing::{
    COVER_ARTWORK_PATH, HD_RADIO_STATUS_PATH, NET_AUDIO_STATUS_PATH, NowPlaying, PlayingKind,
    STATIC_ARTWORK_PATH,
};
pub use picture::{PictureSettingValue, PictureSettings};
pub use reading::{Reading, Sides};
pub use remote_key::RemoteKey;
pub use settings_availability::{
    Availability, GroupAvailability, SettingAvailability, SettingName, SettingsAvailability,
    SettingsGroup,
};
pub use signal::{ChannelLayout, InOut, KhzText, SamplingRate, SignalState, VideoColor};
pub use signal_pages::{
    AUDIO_CHANNELS_PATH, AudioChannelsPage, VIDEO_SIGNAL_PATH, VideoSignalPage,
};
pub use sleep::Sleep;
pub use sound_mode::{SoundModeGroup, SoundModeUse};
pub use sound_mode_list::{SoundModeCategory, SoundModeEntry, SoundModeList};
pub use sound_settings::{
    BALANCE_QUERY, CenterWidthName, LFE_EXTERNAL_INPUT_QUERY, SoundSettingValue, SoundSettings,
    SoundStep,
};
pub use source::Source;
pub use source_list::{SourceInfo, SourceList};
pub use speaker_extras::{
    PLAYBACK_2CH_PATH, Playback2Ch, XLR_ASSIGN_PATH, XlrAssign, XlrOutput, XlrTarget,
};
pub use speaker_setup::{Crossover, SpeakerGroup, SpeakerSetup};
pub use speaker_tables::{
    BASS_PATH, BassSettings, CHANNEL_LEVELS_PATH, CROSSOVERS_PATH, DISTANCES_PATH, DistanceUnit,
    LfeDistribution, SpeakerTable, SubwooferOutputMode, TableEntry,
};
pub use spec::{SpecFeature, SpecGeneration, comm_api_number, spec_feature_of_line};
pub use state::{Change, DeviceState, DiracSlot, Setting, State, ZoneState};
pub use system_settings::{NetworkControl, SYSTEM_SETTINGS_PATH, SystemSettings};
pub use toggle::Toggle;
pub use tone::ToneLevel;
pub use tuner::{
    DAB_QUERIES, DabState, HD_RADIO_QUERIES, HdRadioState, MAX_TUNER_PRESET, PresetForm,
    STATION_NAME_QUERY, TUNER_PRESETS_QUERY, TUNER_QUERIES, TUNER_STATUS_PATH, TunerCommand,
    TunerFrequency, TunerPage, TunerPreset, TunerState,
};
pub use values::{
    AspectRatio, AudioRestorer, AudysseyDsx, Auro3dMode, AuroMatic3dPreset, AutoStandby,
    BluetoothOutputMode, ColorSpace, DabDrc, DabStationOrder, DacFilter, DialogEnhancerLevel,
    DigitalCodec, DimmerMode, DiracFilter, Drc, DynamicCompression, DynamicVolume, EcoMode,
    EffectSpeakerSelection, FrontSpeakers, HdRadioBand, HdTuningMode, HdmiAudioDecode, HdmiOutput,
    Illumination, ImaxAudio, ImaxMode, ImaxSubwooferOutput, InputMode, InputModeState, InputReport,
    MaxHdmiResolution, Mdax, MultiEq, MuteLevel, NoiseReduction, PanelLock, PictureMode,
    PixelDepth, PliizHeightGain, Power, ProLogicMode, ReferenceLevelOffset, RoomSize,
    SpeakerPreset, SurroundBackMode, SurroundLevelCompensation, Trigger, TunerBand, TunerMode,
    VideoProcessingMode, VideoResolution, VolumeDisplay, ZoneChannelMode, ZoneHdmiAudio,
};
pub use video::{HdmiUpscaler, VideoSettingValue, VideoSettings};
pub use video_menu::{
    HdcpMode, NowPlayingDisplay, OnScreenDisplay, OsdVolume, SignalFormat, SourceSetting, TvFormat,
    VideoMenu, VideoMenuPage, VideoMenuPart,
};
pub use volume::{PowerOnVolume, Volume, VolumeMode};
pub use zone::{ReceiverType, Zone};
pub use zone_settings::{
    DEFAULT_QUICK_SELECTS, MAX_QUICK_SELECT, ZoneSettingValue, quick_select_slots,
};
