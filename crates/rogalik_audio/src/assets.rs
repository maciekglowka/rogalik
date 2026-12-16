use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use rogalik_arena::{Arena, Id};
use rogalik_assets::AssetStore;

use crate::{source::AudioSource, AudioError};

pub(crate) struct AudioAssets {
    pub(crate) asset_store: Arc<Mutex<AssetStore>>,
    pub(crate) source_names: HashMap<String, Id<AudioSource>>, // lookup
    pub(crate) sources: Arena<AudioSource>,
}
impl AudioAssets {
    pub(crate) fn new(asset_store: Arc<Mutex<AssetStore>>) -> Self {
        Self {
            asset_store,
            source_names: HashMap::new(),
            sources: Arena::new(),
        }
    }
    /// Applies closure to a single clip identified by name.
    pub(crate) fn with_source_mut(
        &mut self,
        name: &str,
        mut f: impl FnMut(&mut AudioSource),
    ) -> Result<(), AudioError> {
        let source = self
            .sources
            .get_mut(
                self.source_names
                    .get(name)
                    .ok_or_else(|| AudioError::SourceNotFound(name.to_string()))?,
            )
            .ok_or_else(|| AudioError::SourceNotFound(name.to_string()))?;
        f(source);
        Ok(())
    }
    pub(crate) fn update_assets(&mut self) {
        let mut store = self
            .asset_store
            .lock()
            .expect("Can't acquire the asset store");
        for source in self.sources.values_mut() {
            source.check_update(&mut store);
        }
    }
}
