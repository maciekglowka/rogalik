#![doc = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../README.md"))]

#[cfg(target_os = "android")]
mod android;
mod app;
mod engine;
pub mod input;
#[cfg(all(dev_tools, feature = "remote"))]
mod remote;
mod scenes;
mod time;
mod traits;
#[cfg(target_arch = "wasm32")]
mod wasm;

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

pub use log;
pub use scenes::SceneController;
pub use time::{Instant, Timer};
pub use traits::{Game, Scene};

pub use rogalik_audio as audio;
pub use rogalik_math as math;
pub use rogalik_persist as persist;
pub use rogalik_wgpu as wgpu;

pub mod prelude {
    pub use crate::engine::{Context, EngineBuilder, SetupContext};
    pub use crate::scenes::SceneController;
    pub use crate::time::Timer;
    pub use crate::traits::{Game, Scene};

    pub use rogalik_arena::{Arena, Id};
    pub use rogalik_assets::{Asset, AssetContext, AssetError, AssetState};
    pub use rogalik_audio::{
        AudioDeviceParams, AudioError, AudioPlayback, PlaybackController, PlaybackParams,
        PlaybackState,
    };
    pub use rogalik_math::vectors::{Vector2f, Vector2i};
    pub use rogalik_wgpu::{
        AtlasParams, AtlasPosition, Camera2d, Color, FontParams, GraphicsError, Material,
        MaterialParams, MeshParams, PassParams, PostProcessParams, PostProcessStage, Shader,
        ShaderKind, ShaderUniform, SpriteParams, TextParams, TextureData, TextureFiltering,
        TextureRepeat,
    };
}
