pub mod cm360;
pub mod converters;
pub mod fov;
pub mod sensitivity;
pub mod verification;

use bevy::prelude::*;

use crate::camera::{CameraUpdateSet, PlayerCamera};
use fov::sync_camera_fov;
use sensitivity::{CalibratedSensitivity, sync_calibration_from_active_profile};

/// Plugin managing sensitivity calibration (`DPI` / `cm/360` / `DPC`) and camera FOV.
pub struct CalibrationPlugin;

impl Plugin for CalibrationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CalibratedSensitivity>().add_systems(
            Update,
            (
                sync_calibration_from_active_profile,
                sync_camera_fov.run_if(
                    |cal: Res<CalibratedSensitivity>,
                     q: Query<(), (With<PlayerCamera>, Added<Projection>)>| {
                        cal.is_changed() || !q.is_empty()
                    },
                ),
            )
                .chain()
                .before(CameraUpdateSet),
        );
    }
}
