use rogalik::prelude::*;

const FADE_DURATION: f32 = 3.;

// Main game object.
#[derive(Default)]
struct GameState {
    playing: bool,
}
impl Game for GameState {
    fn setup(&mut self, context: &mut SetupContext) {
        context
            .audio
            .load_source("music", "examples/sine.ogg")
            .unwrap();

        // Create camera
        context.graphics.create_camera(1., Vector2f::ZERO);
    }

    fn update(&mut self, context: &mut Context) {
        if self.playing {
            return;
        }
        if let Ok(handle) = context.audio.play("music", PlaybackParams::default()) {
            self.playing = true;
            context
                .audio
                .with_playback_mut(&handle, |playback| {
                    playback.set_processor(
                        |_: &mut [f32; 2], controller: &mut PlaybackController| {
                            let position = controller.position_secs();

                            if position <= FADE_DURATION {
                                // Fade in.
                                controller.volume = position.min(FADE_DURATION) / FADE_DURATION;
                            } else {
                                // Fade out.
                                controller.volume = (controller.duration_secs() - position)
                                    .min(FADE_DURATION)
                                    / FADE_DURATION;
                            }
                        },
                    );
                })
                .unwrap();
        }
    }
}

fn main() {
    let engine = EngineBuilder::new()
        .with_title("RGLK".to_string())
        .with_physical_size(960, 640)
        .with_audio(AudioDeviceParams {
            buffer_secs: 0.01,
            ..Default::default()
        })
        .build(GameState::default());
    engine.run();
}
