use bevy::prelude::*;

use crate::calibration::sensitivity::CalibratedSensitivity;
use crate::camera::PlayerCamera;

/// Reference aspect ratio (`16:9`) used by competitive shooters like Valorant (`103° HFOV -> 70.5328° VFOV`).
pub const REFERENCE_ASPECT_16_9: f64 = 16.0 / 9.0;

/// Converts horizontal FOV (degrees) to vertical FOV (radians) for a given aspect ratio (`width / height`).
///
/// Visual projection only — never affects physical mouse-to-angle rotation.
pub fn horizontal_to_vertical_fov_rad(horizontal_fov_deg: f64, aspect_ratio: f64) -> f32 {
    let half_h_rad = (horizontal_fov_deg.to_radians()) * 0.5;
    let half_v_rad = (half_h_rad.tan() / aspect_ratio).atan();
    (2.0 * half_v_rad) as f32
}

/// Converts vertical FOV (radians) back to horizontal FOV (degrees) for a given aspect ratio.
pub fn vertical_to_horizontal_fov_deg(vertical_fov_rad: f64, aspect_ratio: f64) -> f64 {
    let half_v_rad = vertical_fov_rad * 0.5;
    let half_h_rad = (aspect_ratio * half_v_rad.tan()).atan();
    (2.0 * half_h_rad).to_degrees()
}

/// Keeps the primary camera's `PerspectiveProjection.fov` anchored to the 16:9 vertical FOV
/// equivalent of `calibrated.horizontal_fov_deg` (Hor+ / `MaintainYFOV` parity with Valorant).
pub fn sync_camera_fov(
    calibrated: Res<CalibratedSensitivity>,
    mut cameras: Query<&mut Projection, With<PlayerCamera>>,
) {
    let global_dirty = calibrated.is_changed();
    let target =
        horizontal_to_vertical_fov_rad(calibrated.horizontal_fov_deg, REFERENCE_ASPECT_16_9);

    for mut projection in &mut cameras {
        if !global_dirty && !projection.is_added() {
            continue;
        }
        let needs_update = matches!(
            projection.as_ref(),
            Projection::Perspective(perspective) if (perspective.fov - target).abs() > 1e-5
        );
        if needs_update && let Projection::Perspective(ref mut perspective) = *projection {
            perspective.fov = target;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn horizontal_and_vertical_fov_round_trip() {
        let ar = 16.0 / 9.0;
        let fov_h = 103.0;
        let fov_v_rad = f64::from(horizontal_to_vertical_fov_rad(fov_h, ar));
        // Valorant 103° horizontal at 16:9 corresponds to ~70.53° vertical.
        assert!((fov_v_rad.to_degrees() - 70.5328).abs() < 1e-2);

        let round_trip = vertical_to_horizontal_fov_deg(fov_v_rad, ar);
        assert!((round_trip - fov_h).abs() < 1e-4);
    }

    #[test]
    fn sync_camera_fov_runs_in_ecs_without_query_conflict() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<CalibratedSensitivity>();
        let cam_entity = app
            .world_mut()
            .spawn((
                PlayerCamera,
                Projection::Perspective(PerspectiveProjection {
                    fov: 1.0,
                    ..default()
                }),
            ))
            .id();
        app.add_systems(Update, sync_camera_fov);

        app.update();

        let expected = horizontal_to_vertical_fov_rad(103.0, 16.0 / 9.0);
        let proj = app
            .world()
            .entity(cam_entity)
            .get::<Projection>()
            .expect("camera has projection");
        match proj {
            Projection::Perspective(p) => assert!((p.fov - expected).abs() < 1e-4),
            other => panic!("unexpected projection: {other:?}"),
        }
    }

    #[test]
    fn non_16_9_windows_preserve_valorant_vertical_fov_and_focal_length() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.init_resource::<CalibratedSensitivity>();
        app.world_mut().spawn((
            Window {
                resolution: bevy::window::WindowResolution::new(1920, 1200),
                ..default()
            },
            bevy::window::PrimaryWindow,
        ));
        let cam_entity = app
            .world_mut()
            .spawn((
                PlayerCamera,
                Projection::Perspective(PerspectiveProjection {
                    fov: 1.0,
                    ..default()
                }),
            ))
            .id();
        app.add_systems(Update, sync_camera_fov);
        app.update();

        let expected = horizontal_to_vertical_fov_rad(103.0, REFERENCE_ASPECT_16_9);
        let proj = app
            .world()
            .entity(cam_entity)
            .get::<Projection>()
            .expect("camera has projection");
        match proj {
            Projection::Perspective(p) => assert!((p.fov - expected).abs() < 1e-5),
            other => panic!("unexpected projection: {other:?}"),
        }
    }
}
