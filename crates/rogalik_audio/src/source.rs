use std::{
    io::Cursor,
    sync::{Arc, Mutex},
};
use symphonia::core::{
    audio::SampleBuffer, codecs::DecoderOptions, formats::FormatOptions, io::MediaSourceStream,
    meta::MetadataOptions, probe::Hint,
};

use rogalik_arena::Id;
use rogalik_assets::{Asset, AssetContext, AssetState, AssetStore};

use crate::{
    engine::{AudioState, CHANNEL_COUNT},
    AudioError,
};

pub struct PlaybackParams<'a> {
    pub volume: f32,
    pub pan: f32,
    pub looped: bool,
    pub bus: Option<&'a str>,
}
impl<'a> Default for PlaybackParams<'a> {
    fn default() -> Self {
        Self {
            volume: 1.,
            pan: 0.,
            looped: false,
            bus: None,
        }
    }
}

pub(crate) struct AudioBus {
    pub(crate) volume: f32,
}
impl Default for AudioBus {
    fn default() -> Self {
        Self { volume: 1. }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PlaybackState {
    Playing,
    Paused,
    Finished,
}

pub struct PlaybackController {
    pub volume: f32,
    pub pan: f32,
    pub state: PlaybackState,
    looped: bool,
    cursor: usize,
    sample_rate: usize,
    total_samples: usize,
    channel_count: usize,
}
impl PlaybackController {
    /// Returns total duration of the audio clip in seconds.
    pub fn duration_secs(&self) -> f32 {
        let frame_count = self.total_samples / self.channel_count;
        frame_count as f32 / self.sample_rate as f32
    }
    /// Returns current track position in seconds.
    pub fn position_secs(&self) -> f32 {
        let frame = self.cursor / self.channel_count;
        frame as f32 / self.sample_rate as f32
    }
}

pub trait AudioProcessor {
    fn process(&mut self, frame: &mut [f32; CHANNEL_COUNT], controller: &mut PlaybackController);
}
impl<F> AudioProcessor for F
where
    F: FnMut(&mut [f32; CHANNEL_COUNT], &mut PlaybackController),
{
    fn process(&mut self, frame: &mut [f32; CHANNEL_COUNT], controller: &mut PlaybackController) {
        self(frame, controller);
    }
}

/// Playing instance of an audio source.
pub struct AudioPlayback {
    pub(crate) source: Id<AudioSource>,
    pub(crate) bus: Option<Id<AudioBus>>,
    pub(crate) controller: PlaybackController,
    // Consider allowing more than one?
    // processor: Option<fn(&mut [f32; CHANNEL_COUNT], &mut
    // PlaybackController)>,
    processor: Option<Box<dyn AudioProcessor + Send>>,
}
impl AudioPlayback {
    pub(crate) fn play(
        source: Id<AudioSource>,
        bus: Option<Id<AudioBus>>,
        params: PlaybackParams,
        sample_rate: usize,
    ) -> Self {
        let controller = PlaybackController {
            volume: params.volume,
            pan: params.pan,
            looped: params.looped,
            cursor: 0,
            state: PlaybackState::Playing,
            sample_rate,
            // Those fields should be updated before user can access it in the
            // `next` method.
            total_samples: 0,
            channel_count: 0,
        };

        Self {
            source,
            bus,
            controller,
            processor: None,
        }
    }

    /// Stops playback and invalidates its Id.
    pub fn stop(&mut self) {
        self.controller.state = PlaybackState::Finished;
    }

    /// Temporarily pauses playback, which can be resumed later on.
    pub fn pause(&mut self) {
        self.controller.state = PlaybackState::Paused;
    }

    /// Resumes paused playback.
    pub fn resume(&mut self) {
        self.controller.state = PlaybackState::Playing;
    }

    /// Set user defined playback processor function.
    ///
    /// This function will be executed at each audio frame and can be used to
    /// apply effects such as fade in / out.
    pub fn set_processor(
        &mut self,
        // processor: fn(&mut [f32; CHANNEL_COUNT], &mut PlaybackController),
        processor: impl AudioProcessor + Send + 'static,
    ) {
        self.processor = Some(Box::new(processor));
    }

    /// Fetch next sound samples.
    ///
    /// Returns None on finish.
    pub(crate) fn next(&mut self, source: &AudioSource) -> Option<[f32; CHANNEL_COUNT]> {
        // Update internal values on the first sample fetch.
        if self.controller.total_samples == 0 {
            self.controller.total_samples = source.samples.len();
            self.controller.channel_count = source.channel_count;
        }

        if self.controller.cursor > self.controller.total_samples - self.controller.channel_count {
            if !self.controller.looped {
                return None;
            } else {
                self.controller.cursor = 0;
            }
        }

        let mut frame = match self.controller.channel_count {
            1 => {
                let s = source.samples[self.controller.cursor];
                self.controller.cursor += 1;
                [s, s]
            }
            2 => {
                let l = source.samples[self.controller.cursor];
                let r = source.samples[self.controller.cursor + 1];
                self.controller.cursor += 2;
                [l, r]
            }
            _ => unimplemented!(),
        };

        // Handle user defined processor if present
        if let Some(p) = &mut self.processor {
            p.process(&mut frame, &mut self.controller);
        }

        let [mut l, mut r] = frame;

        // Apply basic pan
        // TODO -> better algorithm?
        l *= (1. - self.controller.pan).clamp(0., 1.);
        r *= (self.controller.pan + 1.).clamp(0., 1.);

        // Apply volume
        l *= self.controller.volume * source.volume;
        r *= self.controller.volume * source.volume;

        Some([l, r])
    }
}

pub(crate) struct AudioSource {
    asset_id: Id<Asset>,
    samples: Vec<f32>,
    channel_count: usize,
    volume: f32,
}
impl AudioSource {
    pub(crate) fn new(asset_id: Id<Asset>) -> Result<Self, AudioError> {
        let source = AudioSource {
            asset_id,
            samples: Vec::new(),
            channel_count: 0,
            volume: 1.,
        };
        Ok(source)
    }

    pub(crate) fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// Checks whether audio source has been fully initialized.
    pub(crate) fn ready(&self) -> bool {
        !self.samples.is_empty()
    }

    /// Hot reload audio asset.
    ///
    /// Since this function is dev only it currently does not spawn a background
    /// thread.
    pub(crate) fn check_update(&mut self, asset_store: &mut AssetStore) {
        if let Some(asset) = asset_store.get(self.asset_id) {
            if asset.state == AssetState::Updated {
                match process_audio_source(asset.data.get().to_vec()) {
                    Ok((samples, channel_count)) => {
                        self.samples = samples;
                        self.channel_count = channel_count;
                    }
                    Err(e) => {
                        log::error!("audio source reload failed: {e}")
                    }
                }
                #[cfg(dev_tools)]
                asset_store.mark_read(self.asset_id);
            }
        }
    }
}

pub(crate) fn load_source(
    state_ref: Arc<Mutex<AudioState>>,
    name: &str,
    path: &str,
) -> Result<(), AudioError> {
    let mut state = state_ref.lock().unwrap();

    let (asset_id, data) = {
        // TODO can those mutexes deadlock?
        let store = &mut state.assets.asset_store.lock().unwrap();
        let asset_id = store.load(path)?;
        let data = store
            .get(asset_id)
            .ok_or_else(|| AudioError::AssetError(format!("invalid asset id: {asset_id:?}")))?
            .data
            .get()
            .to_vec();
        (asset_id, data)
    };

    let source = AudioSource::new(asset_id)?;
    let source_id = state.assets.sources.insert(source);
    state
        .assets
        .source_names
        .insert(name.to_string(), source_id);

    drop(state);

    #[cfg(not(target_arch = "wasm32"))]
    let _ = std::thread::spawn(move || {
        let _ = create_source_data(data, source_id, state_ref);
    });
    #[cfg(target_arch = "wasm32")]
    create_source_data(data, source_id, state_ref)?;

    Ok(())
}

/// Create sample and channel_count data from the audio source asset.
fn create_source_data(
    raw_data: Vec<u8>,
    source_id: Id<AudioSource>,
    state: Arc<Mutex<AudioState>>,
) -> Result<(), AudioError> {
    let (samples, channel_count) = process_audio_source(raw_data)?;

    let assets = &mut state.lock().unwrap().assets;
    let source = assets
        .sources
        .get_mut(&source_id)
        .expect("source must be valid at this point");

    log::debug!(
        "Loaded audio source, samples: {}, channels: {}",
        samples.len(),
        channel_count
    );

    source.samples = samples;
    source.channel_count = channel_count;

    Ok(())
}

/// Converts raw file data into audio samples.
///
/// On success returns (samples, channel_count)
fn process_audio_source(raw_data: Vec<u8>) -> Result<(Vec<f32>, usize), AudioError> {
    let asset_source = Cursor::new(raw_data);
    let source_stream = MediaSourceStream::new(Box::new(asset_source), Default::default());

    let meta_opts = MetadataOptions::default();
    let fmt_opts = FormatOptions {
        enable_gapless: true,
        ..Default::default()
    };

    let mut probed = symphonia::default::get_probe()
        .format(&Hint::new(), source_stream, &fmt_opts, &meta_opts)
        .map_err(|e| AudioError::SourceError(e.to_string()))?;

    // First track only!
    let track = probed
        .format
        .tracks()
        .iter()
        .next()
        .ok_or_else(|| AudioError::SourceError("first track not found".to_string()))?;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AudioError::SourceError(e.to_string()))?;

    let mut samples: Vec<f32> = Vec::new();
    let mut channel_count = 0;

    while let Ok(packet) = probed.format.next_packet() {
        let decoded = decoder
            .decode(&packet)
            .map_err(|e| AudioError::SourceError(e.to_string()))?;

        channel_count = decoded.spec().channels.count();
        if channel_count > 2 {
            // Only mono and stereo tracks are supported.
            return Err(AudioError::SourceError(format!(
                "invalid channel count: {channel_count}"
            )));
        }

        let mut sample_buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
        sample_buf.copy_interleaved_ref(decoded);
        samples.extend(sample_buf.samples());
    }
    Ok((samples, channel_count))
}
