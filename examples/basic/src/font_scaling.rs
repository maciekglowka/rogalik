use rogalik::{input::Scroll, prelude::*};

// Main game object.
struct GameState;
impl Game for GameState {
    fn setup(&mut self, context: &mut SetupContext) {
        // Load a bitmap font
        context
            .graphics
            .load_font_atlas(
                "pixel",
                "examples/font.png",
                AtlasParams::Grid {
                    cols: 16,
                    rows: 6,
                    padding: Some((1, 1)),
                },
                FontParams {
                    // Typically manual spacing is needed for bitmap fonts.
                    character_spacing: Some(0.125),
                    line_spacing: Some(1.125),
                    ..Default::default()
                },
            )
            .unwrap();

        // Load a ttf font
        context
            .graphics
            .load_font("monogram", "examples/monogram.ttf", FontParams::default())
            .unwrap();

        // Create camera
        context.graphics.create_camera(1., Vector2f::ZERO);
    }

    fn update(&mut self, context: &mut Context) {
        // Handle scroll zoom.
        let scroll = match context.input.get_mouse_scroll() {
            Some(Scroll::Pixel(_, y)) => Some(y),
            Some(Scroll::Line(_, y)) => Some(y),
            None => None,
        };
        if let Some(y) = scroll {
            let camera = context.graphics.get_current_camera_mut();
            let scale = camera.get_scale();
            camera.set_scale((scale + y.signum()).max(1.));
        }

        let text = "Hello World!";
        let mono_size = 16.;

        // Font atlas rasterization size.
        let mono_font_size = 16.;

        let pixel_size = 32.;

        let mono_width = context
            .graphics
            .text_dimensions("monogram", text, mono_size)
            .x;
        let pixel_width = context
            .graphics
            .text_dimensions("pixel", text, pixel_size)
            .x;

        context
            .graphics
            .draw_text(
                "monogram",
                text,
                Vector2f::new(-0.5 * mono_width, 2. * mono_size),
                0,
                mono_size,
                TextParams {
                    // Fix rasterization size to the smallest possible pixel
                    // accurate, so the font is not rerendered when zoom scale
                    // changes.
                    font_size: Some(mono_font_size),
                    ..Default::default()
                },
            )
            .unwrap();

        // No need to set scaling for pixel fonts.
        context
            .graphics
            .draw_text(
                "pixel",
                text,
                Vector2f::new(-0.5 * pixel_width, -2. * pixel_size),
                0,
                pixel_size,
                TextParams::default(),
            )
            .unwrap();
    }
}

fn main() {
    let engine = EngineBuilder::new()
        .with_title("RGLK Fonts".to_string())
        .resizable(true)
        .build(GameState);
    engine.run();
}
