//! Asset handle registry populated once at startup.

use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use std::collections::HashMap;

use crate::data::{MODEL_IDS, SFX_IDS};

/// All preloaded asset handles.
#[derive(Resource, Clone)]
pub struct GameAssets {
    pub title_font: Handle<Font>,
    pub body_font: Handle<Font>,
    pub models: HashMap<&'static str, Handle<WorldAsset>>,
    pub sfx: HashMap<&'static str, Handle<AudioSource>>,
    pub bgm_day: Handle<AudioSource>,
    pub bgm_night: Handle<AudioSource>,
    pub waves: Handle<AudioSource>,
    pub vignette: Handle<Image>,
}

impl GameAssets {
    pub fn load(asset_server: &AssetServer) -> Self {
        let title_font = asset_server.load("fonts/SmileySans-Oblique.ttf");
        let body_font = asset_server.load("fonts/LXGWWenKai-Medium.ttf");
        let mut models = HashMap::new();
        for &(name, category) in MODEL_IDS {
            let path = format!("models/{category}/{name}.glb");
            let handle: Handle<WorldAsset> =
                asset_server.load(GltfAssetLabel::Scene(0).from_asset(path));
            models.insert(name, handle);
        }
        let mut sfx = HashMap::new();
        for &id in SFX_IDS {
            let handle: Handle<AudioSource> = asset_server.load(format!("audio/sfx/{id}.wav"));
            sfx.insert(id, handle);
        }
        Self {
            title_font,
            body_font,
            models,
            sfx,
            bgm_day: asset_server.load("audio/music/bgm_day.wav"),
            bgm_night: asset_server.load("audio/music/bgm_night.wav"),
            waves: asset_server.load("audio/ambience/waves.wav"),
            vignette: asset_server.load("textures/ui/vignette.png"),
        }
    }

    pub fn model(&self, id: &str) -> Handle<WorldAsset> {
        self.models
            .get(id)
            .unwrap_or_else(|| panic!("unknown model id {id}"))
            .clone()
    }

    pub fn sfx(&self, id: &str) -> Option<Handle<AudioSource>> {
        self.sfx.get(id).cloned()
    }
}
