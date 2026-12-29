//! Adaptive soundtrack, tide ambience and rate-limited sound effects.

use bevy::audio::{AudioSinkPlayback, Volume};
use bevy::prelude::*;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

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

/// Minimum gap between two plays of the same SFX id. High-frequency combat
/// cues are throttled so boss-wave volleys cannot stack dozens of identical
/// audio entities; musical/result cues stay unthrottled.
#[must_use]
pub fn sfx_min_interval_ms(id: &str) -> Option<u64> {
    match id {
        "hit" => Some(45),
        "harpoon" => Some(55),
        "mortar_fire" => Some(70),
        "explosion" => Some(55),
        "enemy_die" => Some(45),
        "collect_pearl" | "collect_wood" => Some(60),
        "error" => Some(180),
        "ui_click" => Some(35),
        "place" | "upgrade" | "raise" | "sell" => Some(60),
        "repair" | "heal" | "core_hit" | "whoosh" => Some(120),
        "horn" => Some(200),
        "wave_bell" => Some(300),
        _ => None,
    }
}

fn sfx_gate() -> &'static Mutex<HashMap<&'static str, Instant>> {
    static GATE: OnceLock<Mutex<HashMap<&'static str, Instant>>> = OnceLock::new();
    GATE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn throttle_allows(id: &'static str, now: Instant) -> bool {
    let Some(min_gap) = sfx_min_interval_ms(id) else {
        return true;
    };
    let Ok(mut last_played) = sfx_gate().lock() else {
        return true;
    };
    if let Some(previous) = last_played.get(id) {
        if now.saturating_duration_since(*previous) < Duration::from_millis(min_gap) {
            return false;
        }
    }
    last_played.insert(id, now);
    true
}

/// Plays a one-shot sound effect honoring the SFX volume setting and rate limit.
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
    if !throttle_allows(id, Instant::now()) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sfx_throttle_intervals_cover_combat_and_leave_big_cues_free() {
        assert_eq!(sfx_min_interval_ms("harpoon"), Some(55));
        assert_eq!(sfx_min_interval_ms("error"), Some(180));
        assert_eq!(sfx_min_interval_ms("victory"), None);
        assert_eq!(sfx_min_interval_ms("defeat"), None);
    }

    #[test]
    fn throttle_allows_first_play_then_blocks_within_gap() {
        // Use an id that no other unit test touches.
        let id = "sell";
        let t0 = Instant::now() + Duration::from_secs(60);
        assert!(throttle_allows(id, t0));
        assert!(!throttle_allows(id, t0 + Duration::from_millis(20)));
        assert!(throttle_allows(id, t0 + Duration::from_millis(61)));
    }
}
