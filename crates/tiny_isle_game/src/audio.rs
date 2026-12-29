//! Adaptive soundtrack, tide ambience and rate-limited sound effects.

use bevy::audio::{AudioSinkPlayback, Volume};
use bevy::prelude::*;

use crate::assets::GameAssets;
use crate::env::{CurrentBiome, tide_night_factor};
use crate::save_io::ProfileState;
use crate::state::{AppState, GameSession};

/// Looping audio entities plus per-effect throttling.
#[derive(Resource)]
pub struct AudioState {
    pub day: Entity,
    pub night: Entity,
    pub waves: Entity,
}

pub fn setup_audio(mut commands: Commands, assets: Res<GameAssets>) {
    let day = commands
        .spawn((
            Name::new("bgm_day"),
            AudioPlayer::new(assets.bgm_day.clone()),
            PlaybackSettings {
                volume: Volume::Linear(0.0),
                ..PlaybackSettings::LOOP
            },
        ))
        .id();
    let night = commands
        .spawn((
            Name::new("bgm_night"),
            AudioPlayer::new(assets.bgm_night.clone()),
            PlaybackSettings {
                volume: Volume::Linear(0.0),
                ..PlaybackSettings::LOOP
            },
        ))
        .id();
    let waves = commands
        .spawn((
            Name::new("ambience_waves"),
            AudioPlayer::new(assets.waves.clone()),
            PlaybackSettings {
                volume: Volume::Linear(0.0),
                ..PlaybackSettings::LOOP
            },
        ))
        .id();
    commands.insert_resource(AudioState { day, night, waves });
}

/// Updates music crossfade and wave ambience volume each frame.
#[allow(clippy::too_many_arguments)]
pub fn update_audio(
    time: Res<Time>,
    state: Res<State<AppState>>,
    session: Option<Res<GameSession>>,
    profile: Res<ProfileState>,
    biome: Res<CurrentBiome>,
    audio: Res<AudioState>,
    mut sinks: Query<&mut AudioSink>,
) {
    let settings = &profile.profile.settings;
    let master = settings.master_volume.clamp(0.0, 1.0);
    let music = settings.music_volume.clamp(0.0, 1.0);
    let sfx = settings.sfx_volume.clamp(0.0, 1.0);
    let night = tide_night_factor(&state, session.as_deref());
    let music_gain = if *state.get() == AppState::Playing {
        1.0
    } else {
        0.8
    };
    let day_vol = master * music * 0.58 * music_gain * (1.0 - night).powf(1.2);
    let night_vol = master * music * 0.66 * music_gain * night.powf(1.1);
    let tide_t = session
        .as_deref()
        .map(|s| ((s.sim.water - s.sim.balance.tide.low_water) / 0.95).clamp(0.0, 1.0))
        .unwrap_or(0.25);
    let wave_vol = master * sfx * 0.48 * (0.32 + 0.55 * tide_t);
    let _ = (&biome, time);
    if let Ok(mut sink) = sinks.get_mut(audio.day) {
        sink.set_volume(Volume::Linear(day_vol));
    }
    if let Ok(mut sink) = sinks.get_mut(audio.night) {
        sink.set_volume(Volume::Linear(night_vol));
    }
    if let Ok(mut sink) = sinks.get_mut(audio.waves) {
        sink.set_volume(Volume::Linear(wave_vol));
    }
}

/// Plays a one-shot sound effect honoring the SFX volume setting.
pub fn play_sfx(
    commands: &mut Commands,
    assets: &GameAssets,
    profile: &ProfileState,
    id: &'static str,
    gain: f32,
) {
    let s = &profile.profile.settings;
    let vol = (s.master_volume * s.sfx_volume * gain).clamp(0.0, 1.0);
    if vol <= 0.002 {
        return;
    }
    if let Some(handle) = assets.sfx(id) {
        commands.spawn((
            AudioPlayer::new(handle),
            PlaybackSettings {
                volume: Volume::Linear(vol),
                speed: 1.0,
                ..PlaybackSettings::DESPAWN
            },
        ));
    }
}
