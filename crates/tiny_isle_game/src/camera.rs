//! Orbit camera rig, input handling and idle attract animation.

use bevy::input::mouse::{AccumulatedMouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::save_io::ProfileState;
use crate::state::AppState;
use crate::world::{AttractIdle, CameraRig, MainCamera};

/// Updates the orbit rig from input, auto-orbit and screen shake.
#[allow(clippy::too_many_arguments)]
pub fn update_camera_rig(
    time: Res<Time>,
    state: Res<State<AppState>>,
    mut rig: ResMut<CameraRig>,
    mut camera: Query<&mut Transform, With<MainCamera>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window>,
    profile: Res<ProfileState>,
) {
    let dt = time.delta_secs().min(0.05);
    let playing = *state.get() == AppState::Playing;

    // Right-drag orbit while playing.
    rig.dragging_orbit = playing && mouse_buttons.pressed(MouseButton::Right);
    if rig.dragging_orbit {
        rig.desired_yaw -= mouse_motion.delta.x * 0.006;
        rig.desired_pitch = (rig.desired_pitch + mouse_motion.delta.y * 0.004).clamp(0.42, 1.25);
    }

    // Q / E rotate.
    if playing && !rig.dragging_orbit {
        if keys.pressed(KeyCode::KeyQ) {
            rig.desired_yaw += dt * 1.5;
        }
        if keys.pressed(KeyCode::KeyE) {
            rig.desired_yaw -= dt * 1.5;
        }
    }

    // WASD pan on the diorama plane.
    if playing {
        let mut pan = Vec2::ZERO;
        if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
            pan.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
            pan.y -= 1.0;
        }
        if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
            pan.x += 1.0;
        }
        if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
            pan.x -= 1.0;
        }
        if pan != Vec2::ZERO {
            let yaw = rig.desired_yaw;
            let forward = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
            let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
            rig.desired_target += (forward * pan.y + right * pan.x) * dt * 2.8;
            rig.desired_target.x = rig.desired_target.x.clamp(-3.4, 3.4);
            rig.desired_target.z = rig.desired_target.z.clamp(-3.4, 3.4);
        }
    }

    // Wheel zoom.
    let mut scroll = 0.0_f32;
    for ev in wheel.read() {
        scroll += ev.y;
    }
    if scroll.abs() > 0.0 && playing {
        rig.desired_distance = (rig.desired_distance - scroll * 0.85).clamp(9.5, 23.0);
    }

    // Auto orbit in menu/codex modes.
    rig.desired_yaw += rig.auto_orbit * dt;

    // Damped follow.
    let k = 1.0 - (-dt * 9.0).exp();
    rig.target = rig.target.lerp(rig.desired_target, k);
    rig.yaw += (rig.desired_yaw - rig.yaw) * k;
    rig.pitch += (rig.desired_pitch - rig.pitch) * k;
    rig.distance += (rig.desired_distance - rig.distance) * k;

    // Shake decay.
    rig.shake = (rig.shake - dt * 1.9 * (0.4 + rig.shake * 0.6)).max(0.0);
    rig.shake_seed += dt * 37.0;

    let shake = effective_shake(rig.shake, profile.profile.settings.camera_shake);
    // A small zoom punch accompanies bigger shakes; both respect the setting.
    let punch = (shake * 0.22).min(0.45);
    let offset = Vec3::new(
        rig.yaw.sin() * rig.pitch.cos(),
        rig.pitch.sin(),
        rig.yaw.cos() * rig.pitch.cos(),
    ) * (rig.distance - punch).max(2.0);
    let mut eye = rig.target + offset;
    if shake > 0.001 {
        eye += Vec3::new(
            (rig.shake_seed * 1.7).sin() * shake * 0.16,
            (rig.shake_seed * 2.3 + 1.1).sin() * shake * 0.12,
            (rig.shake_seed * 1.3 + 2.4).sin() * shake * 0.16,
        );
    }
    let _ = windows;
    if let Ok(mut transform) = camera.single_mut() {
        *transform = Transform::from_translation(eye).looking_at(rig.target, Vec3::Y);
    }
}

/// Camera shake trauma after applying the player's accessibility setting.
#[must_use]
pub fn effective_shake(trauma: f32, enabled: bool) -> f32 {
    if enabled { trauma.max(0.0) } else { 0.0 }
}

/// Keeps the horizontal field of view usable when the window is resized.
///
/// The camera FOV is authored for 16:9 (35° vertical). Wider windows simply
/// reveal more of the diorama, while narrower / taller windows widen the
/// vertical FOV so the island (and basin) never get cropped horizontally.
pub fn update_camera_fov(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut projections: Query<&mut Projection, With<MainCamera>>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let target = fit_camera_fov(window.resolution.width(), window.resolution.height());
    for mut projection in &mut projections {
        if let Projection::Perspective(persp) = &mut *projection {
            if (persp.fov - target).abs() > 0.0005 {
                persp.fov = target;
            }
        }
    }
}

/// Vertical FOV (radians) for a window of logical size `width × height`.
///
/// At 16:9 or wider the authored 35° vertical FOV is kept; narrower windows
/// widen it (up to 82°) so the horizontal view matches the 16:9 reference and
/// the island is never cropped sideways.
#[must_use]
pub fn fit_camera_fov(width: f32, height: f32) -> f32 {
    const BASE_VFOV: f32 = 35.0_f32 * std::f32::consts::PI / 180.0;
    const REF_ASPECT: f32 = 16.0 / 9.0;
    let aspect = (width.max(1.0) / height.max(1.0)).max(0.2);
    if aspect < REF_ASPECT {
        let half_h = (BASE_VFOV * 0.5).tan() * REF_ASPECT;
        (2.0 * (half_h / aspect).atan()).min(82.0_f32.to_radians())
    } else {
        BASE_VFOV
    }
}

/// Slowly rotates codex preview models.
pub fn spin_attract_models(
    time: Res<Time>,
    mut models: Query<&mut Transform, (With<AttractIdle>, Without<MainCamera>)>,
) {
    for mut t in &mut models {
        t.rotate_y(time.delta_secs() * 0.75);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_fov_keeps_horizontal_view_on_narrow_windows() {
        let base = fit_camera_fov(1600.0, 900.0);
        let wide = fit_camera_fov(2560.0, 1080.0);
        assert!((base - 35.0_f32.to_radians()).abs() < 1e-4);
        assert!(
            (wide - base).abs() < 1e-4,
            "wider windows keep vertical FOV"
        );

        let square = fit_camera_fov(1024.0, 768.0);
        assert!(square > base);
        // Horizontal half-angle must stay at the 16:9 reference value.
        let h_ref = (base * 0.5).tan() * (16.0 / 9.0);
        let h_square = (square * 0.5).tan() * (1024.0 / 768.0);
        assert!((h_ref - h_square).abs() < 1e-4, "{h_ref} vs {h_square}");

        // Extremely tall windows are capped at 82°.
        assert!((fit_camera_fov(400.0, 1200.0) - 82.0_f32.to_radians()).abs() < 1e-4);
    }

    #[test]
    fn camera_shake_setting_can_disable_shake() {
        assert_eq!(effective_shake(0.8, true), 0.8);
        assert_eq!(effective_shake(0.8, false), 0.0);
        assert_eq!(effective_shake(-1.0, true), 0.0);
    }
}
