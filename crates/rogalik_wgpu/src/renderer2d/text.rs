use std::collections::{hash_map::Entry, HashMap};

use crate::{
    assets::{
        font::{get_text_layout, get_textbox_layout, text_key_size, TextLayout},
        WgpuAssets,
    },
    GraphicsError,
};

/// (font, text, 100 * render_size, 100 * font_size, max_width)
type Key = (String, String, u32, u32, u32);

#[derive(Default)]
pub(crate) struct TextCache {
    entries: HashMap<Key, (TextLayout, bool)>,
}
impl TextCache {
    /// Retrieves cached entry and sets its `accessed` flag.
    ///
    /// If entry does not exists, it is created.
    /// If `max_width` is provided a textbox is assumed. Otherwise layouts a
    /// single line text.
    ///
    /// It is expected that font exists (and has prerendered glyphs at requested
    /// size).
    pub(crate) fn get(
        &mut self,
        assets: &WgpuAssets,
        font_name: &str,
        text: &str,
        render_size: f32,
        font_size: f32,
        max_width: Option<f32>,
    ) -> Result<&TextLayout, GraphicsError> {
        let key = (
            font_name.to_string(),
            text.to_string(),
            text_key_size(render_size),
            text_key_size(font_size),
            max_width.unwrap_or(0.) as u32,
        );

        let (layout, accessed) = match self.entries.entry(key) {
            Entry::Occupied(occupied) => occupied.into_mut(),
            Entry::Vacant(vacant) => {
                let font = assets.get_font(font_name).unwrap();
                let layout = if let Some(max_width) = max_width {
                    get_textbox_layout(assets, text, font, render_size, font_size, max_width)?
                } else {
                    get_text_layout(assets, text, font, render_size, font_size)?
                };
                vacant.insert((layout, true))
            }
        };

        *accessed = true;

        Ok(layout)
    }

    /// Cache clean. Should be called after each frame is rendered.
    ///
    /// Layouts that haven't been accessed during current frame will be removed
    /// from cache.
    pub(crate) fn clean(&mut self) {
        self.entries.retain(|_, (_, accessed)| *accessed);

        // Clean the accessed flag for remaining elements.
        self.entries
            .values_mut()
            .for_each(|(_, accessed)| *accessed = false);
    }
}
