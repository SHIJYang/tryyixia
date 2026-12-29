//! Profile and run-snapshot persistence under the user data directory.

use std::fs;
use std::path::PathBuf;

use bevy::prelude::*;
use directories::ProjectDirs;
use tiny_isle_core::{Profile, RunSnapshot, parse_profile, parse_snapshot};

/// Filesystem locations for persistent data.
#[derive(Resource, Clone, Debug)]
pub struct SavePaths {
    pub profile: PathBuf,
    pub run: PathBuf,
}

impl SavePaths {
    pub fn resolve() -> Self {
        let dir = if let Ok(custom) = std::env::var("TINY_ISLE_DATA_DIR") {
            PathBuf::from(custom)
        } else if let Some(dirs) = ProjectDirs::from("com", "tinyisle", "TinyIsle") {
            dirs.data_dir().to_path_buf()
        } else {
            PathBuf::from("tiny_isle_save")
        };
        let _ = fs::create_dir_all(&dir);
        Self {
            profile: dir.join("profile.ron"),
            run: dir.join("run.ron"),
        }
    }
}

/// Current player profile + whether the profile needs saving.
#[derive(Resource, Debug)]
pub struct ProfileState {
    pub profile: Profile,
    pub dirty: bool,
}

impl ProfileState {
    pub fn load(paths: &SavePaths) -> Self {
        let profile = fs::read_to_string(&paths.profile)
            .map(|s| parse_profile(&s))
            .unwrap_or_default();
        Self {
            profile,
            dirty: false,
        }
    }
}

pub fn atomic_write(path: &std::path::Path, contents: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn save_profile_system(paths: Res<SavePaths>, mut profile: ResMut<ProfileState>) {
    if !profile.dirty {
        return;
    }
    write_profile_now(&paths, &mut profile);
}

/// Writes the profile immediately (also used before quitting).
pub fn write_profile_now(paths: &SavePaths, profile: &mut ProfileState) {
    profile.profile.schema_version = tiny_isle_core::save::PROFILE_SCHEMA_VERSION;
    match ron::to_string(&profile.profile) {
        Ok(text) => match atomic_write(&paths.profile, &text) {
            Ok(()) => {
                profile.dirty = false;
                info!("profile saved to {:?}", paths.profile);
            }
            Err(err) => warn!("failed to save profile: {err}"),
        },
        Err(err) => warn!("failed to serialise profile: {err}"),
    }
}

pub fn load_run_snapshot(paths: &SavePaths) -> Option<RunSnapshot> {
    let text = fs::read_to_string(&paths.run).ok()?;
    match parse_snapshot(&text) {
        Ok(snap) => Some(snap),
        Err(err) => {
            warn!("ignoring corrupt run snapshot: {err}");
            None
        }
    }
}

pub fn save_run_snapshot(paths: &SavePaths, snapshot: &RunSnapshot) {
    match ron::to_string(snapshot) {
        Ok(text) => {
            if let Err(err) = atomic_write(&paths.run, &text) {
                warn!("failed to save run snapshot: {err}");
            }
        }
        Err(err) => warn!("failed to serialise run snapshot: {err}"),
    }
}

pub fn clear_run_snapshot(paths: &SavePaths) {
    let _ = fs::remove_file(&paths.run);
}
