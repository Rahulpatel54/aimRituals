use bevy::prelude::*;

/// Normalized per-frame mouse state consumed by camera and gameplay systems.
///
/// Deltas represent raw unaccelerated hardware motion counts, independent of
/// frame rate and OS pointer acceleration.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct MouseFrameInput {
    pub delta_x: f64,
    pub delta_y: f64,
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub left_just_pressed: bool,
    pub right_just_pressed: bool,
}

/// Tracks whether the mouse cursor is currently captured for FPS aiming.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct CursorCaptureState {
    pub captured: bool,
    /// Discards raw deltas on the frame focus/capture is regained to prevent camera jumps.
    pub skip_next_delta: bool,
}
