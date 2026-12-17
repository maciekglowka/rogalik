use rogalik_assets::AssetError;

mod assets;
mod engine;
mod source;

pub use engine::{AudioEngine, AudioSetup};
pub use source::{
    AudioPlayback, AudioProcessor, PlaybackController, PlaybackParams, PlaybackState,
};

#[derive(Clone, Copy)]
pub struct AudioDeviceParams {
    pub sample_rate: usize,
    pub buffer_secs: f32,
}
impl Default for AudioDeviceParams {
    fn default() -> Self {
        Self {
            sample_rate: 44100,
            buffer_secs: 0.1,
        }
    }
}

pub trait AudioInternal {
    /// Creates and initializes the audio context and device.
    fn create_context(&mut self);
    /// Checks if the audio context has been successfully created.
    fn has_context(&self) -> bool;
    /// Updates audio assets, checking for any changes or reloads.
    fn update_assets(&mut self);
    /// Closes audio device and releases resources.
    fn drop_context(&mut self);
    /// Returns `setup` wrapper.
    fn as_setup<'a>(&'a mut self) -> AudioSetup<'a>;
}

#[derive(Debug)]
pub enum AudioError {
    AudioNotReady,
    AssetError(String),
    SourceNotFound(String),
    SourceNotReady(String),
    SourceError(String),
    BusNotFound(String),
    BusExists(String),
    PlaybackNotFound,
}
impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AudioNotReady => {
                write!(f, "audio device is not ready or has not been enabled")
            }
            Self::AssetError(inner) => {
                write!(f, "audio asset error: {inner}")
            }
            Self::SourceNotFound(name) => {
                write!(f, "audio source not found: {name}")
            }
            Self::SourceNotReady(name) => {
                write!(f, "audio source not ready: {name}")
            }
            Self::SourceError(inner) => {
                write!(f, "audio source error: {inner}")
            }
            Self::BusNotFound(inner) => {
                write!(f, "audio bus not found: {inner}")
            }
            Self::BusExists(inner) => {
                write!(f, "audio bus already exists: {inner}")
            }
            Self::PlaybackNotFound => {
                write!(f, "audio playback not found")
            }
        }
    }
}
impl std::error::Error for AudioError {}

impl From<AssetError> for AudioError {
    fn from(value: AssetError) -> Self {
        Self::AssetError(value.to_string())
    }
}
