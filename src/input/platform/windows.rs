use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;

use crate::input::mouse::{CursorCaptureState, MouseFrameInput};

/// Reads raw unaccelerated mouse motion (`AccumulatedMouseMotion` backed by
/// Windows `WM_INPUT` via winit) and button state into [`MouseFrameInput`].
pub fn collect_raw_mouse_input(
    accumulated_motion: Res<AccumulatedMouseMotion>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut capture: ResMut<CursorCaptureState>,
    mut frame_input: ResMut<MouseFrameInput>,
) {
    if !capture.captured {
        let zero = MouseFrameInput::default();
        if *frame_input != zero {
            *frame_input = zero;
        }
        return;
    }

    let (delta_x, delta_y) = if capture.skip_next_delta {
        capture.skip_next_delta = false;
        (0.0, 0.0)
    } else {
        let delta = accumulated_motion.delta;
        (f64::from(delta.x), f64::from(delta.y))
    };

    let next = MouseFrameInput {
        delta_x,
        delta_y,
        left_pressed: mouse_buttons.pressed(MouseButton::Left),
        right_pressed: mouse_buttons.pressed(MouseButton::Right),
        left_just_pressed: mouse_buttons.just_pressed(MouseButton::Left),
        right_just_pressed: mouse_buttons.just_pressed(MouseButton::Right),
    };

    if *frame_input != next {
        *frame_input = next;
    }
}
