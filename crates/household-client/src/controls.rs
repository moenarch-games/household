//! The keys, over the shared `input-bindings` runtime: the action catalog with its default
//! strokes, physical keys in, held actions and presses out. Dragging and the wheel are analog
//! and go to the camera directly ([`crate::game`]).

use input_bindings_core::{
    ActionDefinition, ActionRegistry, Binding, DeviceClass, InputRuntime, InputRuntimeOptions,
    InputStroke, KeyMatch, KeyStroke, Modifiers, RepeatPolicy, RuntimeActionPhase, RuntimeDecision,
    SemanticControlState, WhenExpr,
};
use winit::keyboard::KeyCode;

pub const PAN_AHEAD: &str = "camera.panAhead";
pub const PAN_BACK: &str = "camera.panBack";
pub const PAN_LEFT: &str = "camera.panLeft";
pub const PAN_RIGHT: &str = "camera.panRight";
pub const TURN_LEFT: &str = "camera.turnLeft";
pub const TURN_RIGHT: &str = "camera.turnRight";
pub const ZOOM_IN: &str = "camera.zoomIn";
pub const ZOOM_OUT: &str = "camera.zoomOut";
pub const FOLLOW: &str = "camera.follow";
pub const PAUSE: &str = "time.pause";
pub const SLOW: &str = "time.normal";
pub const FAST: &str = "time.fast";
pub const FASTER: &str = "time.faster";
pub const NEXT_PERSON: &str = "people.next";
pub const BUILD: &str = "build.toggle";
pub const TURN_PIECE: &str = "build.turn";
pub const SELL: &str = "build.sell";
pub const WALLS: &str = "view.walls";
pub const HELP: &str = "panel.help";
pub const CANCEL: &str = "game.cancel";

const CATALOG: [(&str, &str, &[&str]); 20] = [
    (PAN_AHEAD, "Move the camera ahead", &["KeyW", "ArrowUp"]),
    (PAN_BACK, "Move the camera back", &["KeyS", "ArrowDown"]),
    (PAN_LEFT, "Move the camera left", &["KeyA", "ArrowLeft"]),
    (PAN_RIGHT, "Move the camera right", &["KeyD", "ArrowRight"]),
    (TURN_LEFT, "Turn the camera left", &["KeyQ"]),
    (TURN_RIGHT, "Turn the camera right", &["KeyE"]),
    (ZOOM_IN, "Closer", &["Equal", "NumpadAdd"]),
    (ZOOM_OUT, "Farther", &["Minus", "NumpadSubtract"]),
    (FOLLOW, "Look at the selected person", &["KeyC"]),
    (PAUSE, "Pause", &["Space"]),
    (SLOW, "Normal speed", &["Digit1"]),
    (FAST, "Fast", &["Digit2"]),
    (FASTER, "Fastest", &["Digit3"]),
    (NEXT_PERSON, "Next person", &["Tab"]),
    (BUILD, "Build and furnish, or back", &["KeyB"]),
    (TURN_PIECE, "Turn the piece", &["KeyR"]),
    (SELL, "Sell the piece", &["Delete", "KeyX"]),
    (WALLS, "Show walls cut, up or down", &["KeyV"]),
    (HELP, "Help", &["KeyH"]),
    (CANCEL, "Cancel", &["Escape"]),
];

/// Keys resolve at once; nothing in the catalog waits for a second stroke.
const NO_CLOCK_MS: u64 = 0;

fn key(code: &str) -> InputStroke {
    InputStroke::Keyboard(KeyStroke {
        key: KeyMatch::Physical {
            value: code.to_owned(),
        },
        modifiers: Modifiers::default(),
    })
}

/// The keys of an action, for the help.
pub fn keys_of(action: &str) -> String {
    let known = CATALOG.iter().find(|(id, ..)| *id == action);
    let keys = known.map_or(&[][..], |(_, _, keys)| keys);
    let name = |key: &&str| {
        let short = key.trim_start_matches("Key").trim_start_matches("Digit");
        short.trim_start_matches("Arrow").to_owned()
    };
    keys.iter().map(name).next().unwrap_or_default()
}

fn registry() -> ActionRegistry {
    ActionRegistry {
        actions: CATALOG
            .iter()
            .map(|&(id, title, keys)| ActionDefinition {
                title: title.to_owned(),
                description: None,
                category_path: vec![id.split('.').next().unwrap_or(id).to_owned()],
                repeat_policy: RepeatPolicy::Never,
                allowed_devices: vec![DeviceClass::Keyboard],
                defaults: keys
                    .iter()
                    .enumerate()
                    .map(|(i, code)| Binding {
                        id: format!("{id}.{i}"),
                        action: id.to_owned(),
                        sequence: vec![key(code)],
                        when: WhenExpr::Always,
                        priority: 0,
                    })
                    .collect(),
                provenance: None,
                id: id.to_owned(),
            })
            .collect(),
    }
}

pub struct Controls {
    runtime: InputRuntime,
    held: SemanticControlState,
    pressed: Vec<String>,
}

impl Controls {
    pub fn new() -> Self {
        let runtime = InputRuntime::new(registry(), None, InputRuntimeOptions::default());
        let report = runtime.validation_report();
        assert!(
            report.valid && report.diagnostics.is_empty(),
            "the control catalog is invalid: {:?}",
            report.diagnostics
        );
        Self {
            runtime,
            held: SemanticControlState::new(),
            pressed: Vec::new(),
        }
    }

    pub fn key(&mut self, code: KeyCode, down: bool, repeat: bool) {
        let stroke = key(&format!("{code:?}"));
        let decisions = if down {
            self.runtime.input_down(stroke, repeat, NO_CLOCK_MS)
        } else {
            self.runtime.input_up(&stroke, NO_CLOCK_MS)
        };
        self.apply(&decisions);
    }

    /// Lets every key go, when the window loses the keyboard.
    pub fn release_all(&mut self) {
        let decision = self.runtime.reset("focusLost");
        self.apply(&[decision]);
    }

    fn apply(&mut self, decisions: &[RuntimeDecision]) {
        self.held.apply_decisions(decisions);
        for dispatch in decisions.iter().flat_map(|decision| &decision.dispatches) {
            if dispatch.phase == RuntimeActionPhase::Press && !dispatch.repeat {
                self.pressed.push(dispatch.action.clone());
            }
        }
    }

    /// The actions pressed since the last call.
    pub fn take_pressed(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pressed)
    }

    /// +1, 0 or −1 by which of the two are held.
    pub fn axis(&self, less: &str, more: &str) -> f32 {
        let held = |action| f32::from(u8::from(self.held.is_held(action)));
        held(more) - held(less)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_press_and_hold_actions() {
        let mut controls = Controls::new();
        controls.key(KeyCode::Space, true, false);
        controls.key(KeyCode::Space, true, true);
        controls.key(KeyCode::KeyD, true, false);
        assert_eq!(controls.take_pressed(), [PAUSE, PAN_RIGHT]);
        assert!((controls.axis(PAN_LEFT, PAN_RIGHT) - 1.0).abs() < f32::EPSILON);
        controls.release_all();
        assert!(controls.axis(PAN_LEFT, PAN_RIGHT).abs() < f32::EPSILON);
        assert_eq!(keys_of(BUILD), "B");
    }
}
