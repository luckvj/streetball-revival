//! PlayStation controllers read through Apple's `GameController.framework` on
//! macOS (`GCController` / `GCExtendedGamepad`).
//!
//! On macOS, `gilrs` 0.11 reads controllers through IOKit HID and connects a
//! Bluetooth DualSense / DualShock 4, but receives no button or stick reports
//! once macOS switches the pad into its extended Bluetooth report mode
//! (streetball-revival issue #5). Apple's `GameController.framework` handles
//! Bluetooth and USB PlayStation controllers natively without requiring Input
//! Monitoring permission.
//!
//! To avoid duplicating a USB-connected Sony controller that `gilrs` already
//! drives, this backend watches whether any non-`GameController` Sony pad in
//! Bevy has emitted live input. If `gilrs` is already delivering input for the
//! connected Sony pads, this backend stays idle; otherwise, once a
//! `GameController` Sony pad produces input while `gilrs` remains silent, this
//! backend connects it as a Bevy `Gamepad` (with Sony's vendor id `0x054c` so
//! PlayStation button prompts activate automatically) and disconnects any
//! silent ghost Sony entity from `gilrs`.

use std::collections::{HashMap, HashSet};

use bevy::input::gamepad::{GamepadAxis, GamepadButton};
#[cfg(target_os = "macos")]
use bevy::{
    input::gamepad::{
        GamepadConnection, GamepadConnectionEvent, RawGamepadAxisChangedEvent,
        RawGamepadButtonChangedEvent, RawGamepadEvent,
    },
    prelude::*,
    window::Window,
};

/// Sony's USB/Bluetooth vendor id.
#[cfg(target_os = "macos")]
pub const SONY_VENDOR_ID: u16 = 0x054c;
pub const DUALSENSE_PRODUCT_ID: u16 = 0x0ce6;
pub const DUALSENSE_EDGE_PRODUCT_ID: u16 = 0x0df2;
pub const DUALSHOCK4_PRODUCT_ID: u16 = 0x09cc;

/// Buttons mapped from `GCExtendedGamepad` into Bevy's `GamepadButton`.
pub const BUTTONS: [GamepadButton; 15] = [
    GamepadButton::West,         // Square (GCExtendedGamepad.buttonX)
    GamepadButton::South,        // Cross (GCExtendedGamepad.buttonA)
    GamepadButton::East,         // Circle (GCExtendedGamepad.buttonB)
    GamepadButton::North,        // Triangle (GCExtendedGamepad.buttonY)
    GamepadButton::LeftTrigger,  // L1 (leftShoulder)
    GamepadButton::RightTrigger, // R1 (rightShoulder)
    GamepadButton::Select,       // Create / Share (buttonOptions)
    GamepadButton::Start,        // Options (buttonMenu)
    GamepadButton::LeftThumb,    // L3 (leftThumbstickButton)
    GamepadButton::RightThumb,   // R3 (rightThumbstickButton)
    GamepadButton::Mode,         // PS (buttonHome)
    GamepadButton::DPadUp,       // dpad.up
    GamepadButton::DPadRight,    // dpad.right
    GamepadButton::DPadDown,     // dpad.down
    GamepadButton::DPadLeft,     // dpad.left
];

/// Sticks in Bevy order: LX, LY, RX, RY (up positive, matching `GCControllerDirectionPad`).
pub const STICKS: [GamepadAxis; 4] = [
    GamepadAxis::LeftStickX,
    GamepadAxis::LeftStickY,
    GamepadAxis::RightStickX,
    GamepadAxis::RightStickY,
];

/// One snapshot of a `GCExtendedGamepad`'s controls.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub sticks: [f32; 4],
    pub triggers: [f32; 2],
    pub buttons: [bool; BUTTONS.len()],
}

impl State {
    /// Whether any button is pressed, trigger pulled, or stick deflected past a
    /// small deadzone.
    pub fn has_activity(&self) -> bool {
        self.buttons.iter().any(|&b| b)
            || self.triggers.iter().any(|&t| t > 0.15)
            || self.sticks.iter().any(|&s| s.abs() > 0.2)
    }
}

/// Identifies a PlayStation controller from `GCController.vendorName` and
/// `GCController.productCategory`, returning `(display_name, product_id)`.
pub fn identify_sony_controller(
    vendor_name: &str,
    product_category: &str,
) -> Option<(&'static str, u16)> {
    let combined = format!(
        "{} {}",
        vendor_name.to_ascii_lowercase(),
        product_category.to_ascii_lowercase()
    );
    if combined.contains("dualsense edge") {
        Some((
            "DualSense Edge Wireless Controller",
            DUALSENSE_EDGE_PRODUCT_ID,
        ))
    } else if combined.contains("dualsense") || combined.contains("ps5") {
        Some(("DualSense Wireless Controller", DUALSENSE_PRODUCT_ID))
    } else if combined.contains("dualshock")
        || combined.contains("ps4")
        || combined.contains("playstation")
    {
        Some(("DUALSHOCK 4 Wireless Controller", DUALSHOCK4_PRODUCT_ID))
    } else {
        None
    }
}

/// Snapshot of one `GCController` returned by the platform bridge.
#[derive(Clone, Debug, PartialEq)]
pub struct ControllerSnapshot {
    /// Stable pointer/handle id for the `GCController` instance.
    pub id: usize,
    pub name: &'static str,
    pub product_id: u16,
    pub state: State,
}

/// Tracks which `GCController` instances have taken over from a silent `gilrs`
/// Sony pad. Kept platform-independent so deduplication rules are unit-tested
/// on every OS.
#[derive(Default)]
pub struct TakeoverTracker {
    /// Consecutive frames a `GCController` showed activity while `gilrs` had
    /// fewer live Sony pads than `GCController` sees.
    pending_frames: HashMap<usize, u8>,
    /// `GCController` ids currently promoted to active Bevy gamepads.
    active: HashSet<usize>,
}

/// Number of frames of `GCController` activity required with silent `gilrs`
/// before promoting a controller (lets `gilrs` report first on USB-C).
const ACTIVATION_FRAMES: u8 = 2;

impl TakeoverTracker {
    /// Updates promotion state for the currently connected `GCController`s
    /// given the number of live Sony gamepads already delivering input through
    /// `gilrs`. Returns whether `id` should be active this frame.
    pub fn update(
        &mut self,
        snapshots: &[ControllerSnapshot],
        gilrs_live_sony_count: usize,
    ) -> HashSet<usize> {
        let present: HashSet<usize> = snapshots.iter().map(|s| s.id).collect();
        self.pending_frames.retain(|id, _| present.contains(id));
        self.active.retain(|id| present.contains(id));

        // If gilrs is already delivering live input for all connected Sony pads,
        // stand down so USB-C never produces duplicate events.
        if gilrs_live_sony_count >= snapshots.len() {
            self.pending_frames.clear();
            self.active.clear();
            return HashSet::new();
        }
        let max_active = snapshots.len().saturating_sub(gilrs_live_sony_count);
        if self.active.len() > max_active {
            // Prefer keeping pads that are actively reporting input this frame.
            let mut active_ids: Vec<usize> = self.active.iter().copied().collect();
            active_ids.sort_by_key(|id| {
                let busy = snapshots
                    .iter()
                    .find(|s| s.id == *id)
                    .is_some_and(|s| s.state.has_activity());
                (!busy, *id)
            });
            for id in active_ids.into_iter().skip(max_active) {
                self.active.remove(&id);
                self.pending_frames.remove(&id);
            }
        }

        for snap in snapshots {
            if self.active.contains(&snap.id) {
                continue;
            }
            if snap.state.has_activity() {
                if self.active.len() < max_active {
                    let count = self.pending_frames.entry(snap.id).or_insert(0);
                    *count = count.saturating_add(1);
                    if *count >= ACTIVATION_FRAMES {
                        self.active.insert(snap.id);
                    }
                }
            } else {
                self.pending_frames.remove(&snap.id);
            }
        }
        self.active.clone()
    }
}

fn clamp_axis(value: f32, lo: f32, hi: f32) -> f32 {
    if value.is_finite() {
        value.clamp(lo, hi)
    } else {
        0.0
    }
}

/// Button/trigger and stick axis changes returned by [`diff_state`].
pub type StateDiff = (Vec<(GamepadButton, f32)>, Vec<(GamepadAxis, f32)>);

/// Computes button/trigger and stick deltas between `last` and `next`.
pub fn diff_state(last: &State, next: &State) -> StateDiff {
    let mut buttons = Vec::new();
    for (k, &b) in BUTTONS.iter().enumerate() {
        if next.buttons[k] != last.buttons[k] {
            buttons.push((b, if next.buttons[k] { 1.0 } else { 0.0 }));
        }
    }
    for (k, b) in [GamepadButton::LeftTrigger2, GamepadButton::RightTrigger2]
        .into_iter()
        .enumerate()
    {
        let value = clamp_axis(next.triggers[k], 0.0, 1.0);
        if (value - last.triggers[k]).abs() > 0.002 {
            buttons.push((b, value));
        }
    }
    let mut axes = Vec::new();
    for (k, &axis) in STICKS.iter().enumerate() {
        let value = clamp_axis(next.sticks[k], -1.0, 1.0);
        if (value - last.sticks[k]).abs() > 0.002 {
            axes.push((axis, value));
        }
    }
    (buttons, axes)
}

/// Computes the button/axis delta for one frame given window focus, updating
/// `last`. When unfocused, transitions any held state back to [`State::default`]
/// so inputs release cleanly instead of sticking.
pub fn step_pad_state(last: &mut State, next: &State, focused: bool) -> Option<StateDiff> {
    let target = if focused { *next } else { State::default() };
    if *last == target {
        return None;
    }
    let diff = diff_state(last, &target);
    *last = target;
    Some(diff)
}

#[cfg(target_os = "macos")]
mod runtime {
    use super::*;

    struct Pad {
        entity: Entity,
        last: State,
    }

    #[derive(Resource, Default)]
    struct MacGcPads {
        pads: HashMap<usize, Pad>,
        gilrs_live_sony: HashSet<Entity>,
        tracker: TakeoverTracker,
    }

    pub struct MacGameControllerPlugin;

    impl Plugin for MacGameControllerPlugin {
        fn build(&self, app: &mut App) {
            app.init_resource::<MacGcPads>()
                .add_systems(PreUpdate, pump.before(bevy::input::InputSystems));
        }
    }

    fn gamepad_has_activity(pad: &Gamepad) -> bool {
        pad.get_pressed().next().is_some()
            || pad.left_stick().length() > 0.2
            || pad.right_stick().length() > 0.2
    }

    #[allow(clippy::too_many_arguments)]
    fn pump(
        mut commands: Commands,
        mut state: ResMut<MacGcPads>,
        gamepads: Query<(Entity, &Gamepad)>,
        windows: Query<&Window>,
        mut raw: MessageWriter<RawGamepadEvent>,
        mut connections: MessageWriter<GamepadConnectionEvent>,
        mut buttons: MessageWriter<RawGamepadButtonChangedEvent>,
        mut axes: MessageWriter<RawGamepadAxisChangedEvent>,
    ) {
        let state = &mut *state;
        let ours: HashSet<Entity> = state.pads.values().map(|p| p.entity).collect();

        // Track which non-GC Sony gamepads (gilrs) are alive and delivering input.
        let present_gilrs_sony: Vec<(Entity, &Gamepad)> = gamepads
            .iter()
            .filter(|(e, g)| !ours.contains(e) && g.vendor_id() == Some(SONY_VENDOR_ID))
            .collect();
        state
            .gilrs_live_sony
            .retain(|e| present_gilrs_sony.iter().any(|(pe, _)| pe == e));
        for &(entity, pad) in &present_gilrs_sony {
            if gamepad_has_activity(pad) {
                state.gilrs_live_sony.insert(entity);
            }
        }

        let snapshots = objc_gc::poll_sony_controllers();
        let active_ids = state
            .tracker
            .update(&snapshots, state.gilrs_live_sony.len());

        let mut send_connection =
            |raw: &mut MessageWriter<RawGamepadEvent>,
             entity: Entity,
             connection: GamepadConnection| {
                let event = GamepadConnectionEvent::new(entity, connection);
                raw.write(event.clone().into());
                connections.write(event);
            };

        // Disconnect any GC pads that went away or stood down in favour of gilrs.
        let stale: Vec<usize> = state
            .pads
            .keys()
            .copied()
            .filter(|id| !active_ids.contains(id))
            .collect();
        for id in stale {
            if let Some(pad) = state.pads.remove(&id) {
                send_connection(&mut raw, pad.entity, GamepadConnection::Disconnected);
                commands.entity(pad.entity).despawn();
            }
        }

        // If GameController has taken over, hide any silent ghost Sony pads from
        // gilrs so Choose Sides does not display a dead duplicate controller.
        if !active_ids.is_empty() {
            for &(entity, _) in &present_gilrs_sony {
                if !state.gilrs_live_sony.contains(&entity) {
                    send_connection(&mut raw, entity, GamepadConnection::Disconnected);
                }
            }
        }

        let focused = windows.iter().any(|w| w.focused);
        if !focused {
            let neutral = State::default();
            for pad in state.pads.values_mut() {
                if let Some((changed_buttons, changed_axes)) =
                    step_pad_state(&mut pad.last, &neutral, false)
                {
                    for (b, v) in changed_buttons {
                        let e = RawGamepadButtonChangedEvent::new(pad.entity, b, v);
                        raw.write(e.into());
                        buttons.write(e);
                    }
                    for (axis, v) in changed_axes {
                        let e = RawGamepadAxisChangedEvent::new(pad.entity, axis, v);
                        raw.write(e.into());
                        axes.write(e);
                    }
                }
            }
        }
        for snap in snapshots {
            if !active_ids.contains(&snap.id) {
                continue;
            }
            let pad = state.pads.entry(snap.id).or_insert_with(|| {
                let entity = commands.spawn_empty().id();
                info!("controller read over Apple GameController: {}", snap.name);
                send_connection(
                    &mut raw,
                    entity,
                    GamepadConnection::Connected {
                        name: snap.name.to_string(),
                        vendor_id: Some(SONY_VENDOR_ID),
                        product_id: Some(snap.product_id),
                    },
                );
                Pad {
                    entity,
                    last: State::default(),
                }
            });
            if let Some((changed_buttons, changed_axes)) =
                step_pad_state(&mut pad.last, &snap.state, focused)
            {
                for (b, v) in changed_buttons {
                    let e = RawGamepadButtonChangedEvent::new(pad.entity, b, v);
                    raw.write(e.into());
                    buttons.write(e);
                }
                for (axis, v) in changed_axes {
                    let e = RawGamepadAxisChangedEvent::new(pad.entity, axis, v);
                    raw.write(e.into());
                    axes.write(e);
                }
            }
        }
    }

    /// Minimal Objective-C runtime bridge to `GameController.framework`.
    /// Casts `objc_msgSend` to exact non-variadic function pointer types so
    /// calls follow the macOS ABI on both Apple Silicon (`aarch64`) and Intel
    /// (`x86_64`).
    mod objc_gc {
        use std::ffi::{CStr, c_char, c_void};

        use super::{ControllerSnapshot, State, identify_sony_controller};

        #[link(name = "GameController", kind = "framework")]
        unsafe extern "C" {}

        #[link(name = "Foundation", kind = "framework")]
        unsafe extern "C" {}

        #[link(name = "objc", kind = "dylib")]
        unsafe extern "C" {
            fn objc_getClass(name: *const c_char) -> *mut c_void;
            fn sel_registerName(name: *const c_char) -> *mut c_void;
            fn objc_msgSend();
            fn objc_autoreleasePoolPush() -> *mut c_void;
            fn objc_autoreleasePoolPop(pool: *mut c_void);
        }

        #[inline]
        unsafe fn sel(name: &CStr) -> *mut c_void {
            unsafe { sel_registerName(name.as_ptr()) }
        }

        #[inline]
        unsafe fn msg_obj(obj: *mut c_void, selector: *mut c_void) -> *mut c_void {
            if obj.is_null() {
                return std::ptr::null_mut();
            }
            let f: extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            f(obj, selector)
        }

        #[inline]
        unsafe fn msg_usize(obj: *mut c_void, selector: *mut c_void) -> usize {
            if obj.is_null() {
                return 0;
            }
            let f: extern "C" fn(*mut c_void, *mut c_void) -> usize =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            f(obj, selector)
        }

        #[inline]
        unsafe fn msg_obj_at(obj: *mut c_void, selector: *mut c_void, index: usize) -> *mut c_void {
            if obj.is_null() {
                return std::ptr::null_mut();
            }
            let f: extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            f(obj, selector, index)
        }

        #[inline]
        unsafe fn msg_bool(obj: *mut c_void, selector: *mut c_void) -> bool {
            if obj.is_null() {
                return false;
            }
            let f: extern "C" fn(*mut c_void, *mut c_void) -> i8 =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            f(obj, selector) != 0
        }

        #[inline]
        unsafe fn msg_f32(obj: *mut c_void, selector: *mut c_void) -> f32 {
            if obj.is_null() {
                return 0.0;
            }
            let f: extern "C" fn(*mut c_void, *mut c_void) -> f32 =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            f(obj, selector)
        }

        unsafe fn nsstring_to_string(ns: *mut c_void) -> String {
            if ns.is_null() {
                return String::new();
            }
            let sel_utf8 = unsafe { sel(c"UTF8String") };
            let f: extern "C" fn(*mut c_void, *mut c_void) -> *const c_char =
                unsafe { std::mem::transmute(objc_msgSend as *const ()) };
            let ptr = f(ns, sel_utf8);
            if ptr.is_null() {
                return String::new();
            }
            unsafe { CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }

        unsafe fn button_pressed(btn: *mut c_void, sel_pressed: *mut c_void) -> bool {
            unsafe { msg_bool(btn, sel_pressed) }
        }

        unsafe fn control_value(ctrl: *mut c_void, sel_value: *mut c_void) -> f32 {
            unsafe { msg_f32(ctrl, sel_value) }
        }

        pub fn poll_sony_controllers() -> Vec<ControllerSnapshot> {
            unsafe {
                let pool = objc_autoreleasePoolPush();
                let mut out = Vec::new();
                let cls = objc_getClass(c"GCController".as_ptr());
                if !cls.is_null() {
                    let controllers = msg_obj(cls, sel(c"controllers"));
                    let count = msg_usize(controllers, sel(c"count"));
                    let sel_at = sel(c"objectAtIndex:");
                    let sel_vendor = sel(c"vendorName");
                    let sel_cat = sel(c"productCategory");
                    let sel_ext = sel(c"extendedGamepad");
                    let sel_pressed = sel(c"isPressed");
                    let sel_value = sel(c"value");

                    let sel_a = sel(c"buttonA");
                    let sel_b = sel(c"buttonB");
                    let sel_x = sel(c"buttonX");
                    let sel_y = sel(c"buttonY");
                    let sel_l1 = sel(c"leftShoulder");
                    let sel_r1 = sel(c"rightShoulder");
                    let sel_l2 = sel(c"leftTrigger");
                    let sel_r2 = sel(c"rightTrigger");
                    let sel_options = sel(c"buttonOptions");
                    let sel_menu = sel(c"buttonMenu");
                    let sel_l3 = sel(c"leftThumbstickButton");
                    let sel_r3 = sel(c"rightThumbstickButton");
                    let sel_home = sel(c"buttonHome");
                    let sel_dpad = sel(c"dpad");
                    let sel_up = sel(c"up");
                    let sel_right = sel(c"right");
                    let sel_down = sel(c"down");
                    let sel_left = sel(c"left");
                    let sel_lstick = sel(c"leftThumbstick");
                    let sel_rstick = sel(c"rightThumbstick");
                    let sel_xaxis = sel(c"xAxis");
                    let sel_yaxis = sel(c"yAxis");

                    for idx in 0..count {
                        let controller = msg_obj_at(controllers, sel_at, idx);
                        if controller.is_null() {
                            continue;
                        }
                        let vendor = nsstring_to_string(msg_obj(controller, sel_vendor));
                        let category = nsstring_to_string(msg_obj(controller, sel_cat));
                        let Some((name, product_id)) = identify_sony_controller(&vendor, &category)
                        else {
                            continue;
                        };
                        let ext = msg_obj(controller, sel_ext);
                        if ext.is_null() {
                            continue;
                        }
                        let dpad = msg_obj(ext, sel_dpad);
                        let lstick = msg_obj(ext, sel_lstick);
                        let rstick = msg_obj(ext, sel_rstick);

                        let state = State {
                            sticks: [
                                super::clamp_axis(
                                    control_value(msg_obj(lstick, sel_xaxis), sel_value),
                                    -1.0,
                                    1.0,
                                ),
                                super::clamp_axis(
                                    control_value(msg_obj(lstick, sel_yaxis), sel_value),
                                    -1.0,
                                    1.0,
                                ),
                                super::clamp_axis(
                                    control_value(msg_obj(rstick, sel_xaxis), sel_value),
                                    -1.0,
                                    1.0,
                                ),
                                super::clamp_axis(
                                    control_value(msg_obj(rstick, sel_yaxis), sel_value),
                                    -1.0,
                                    1.0,
                                ),
                            ],
                            triggers: [
                                super::clamp_axis(
                                    control_value(msg_obj(ext, sel_l2), sel_value),
                                    0.0,
                                    1.0,
                                ),
                                super::clamp_axis(
                                    control_value(msg_obj(ext, sel_r2), sel_value),
                                    0.0,
                                    1.0,
                                ),
                            ],
                            buttons: [
                                button_pressed(msg_obj(ext, sel_x), sel_pressed),
                                button_pressed(msg_obj(ext, sel_a), sel_pressed),
                                button_pressed(msg_obj(ext, sel_b), sel_pressed),
                                button_pressed(msg_obj(ext, sel_y), sel_pressed),
                                button_pressed(msg_obj(ext, sel_l1), sel_pressed),
                                button_pressed(msg_obj(ext, sel_r1), sel_pressed),
                                button_pressed(msg_obj(ext, sel_options), sel_pressed),
                                button_pressed(msg_obj(ext, sel_menu), sel_pressed),
                                button_pressed(msg_obj(ext, sel_l3), sel_pressed),
                                button_pressed(msg_obj(ext, sel_r3), sel_pressed),
                                button_pressed(msg_obj(ext, sel_home), sel_pressed),
                                button_pressed(msg_obj(dpad, sel_up), sel_pressed),
                                button_pressed(msg_obj(dpad, sel_right), sel_pressed),
                                button_pressed(msg_obj(dpad, sel_down), sel_pressed),
                                button_pressed(msg_obj(dpad, sel_left), sel_pressed),
                            ],
                        };
                        out.push(ControllerSnapshot {
                            id: controller as usize,
                            name,
                            product_id,
                            state,
                        });
                    }
                }
                objc_autoreleasePoolPop(pool);
                out
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use runtime::MacGameControllerPlugin;

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(id: usize, active: bool) -> ControllerSnapshot {
        let mut state = State::default();
        if active {
            state.buttons[1] = true; // Cross
        }
        ControllerSnapshot {
            id,
            name: "DualSense Wireless Controller",
            product_id: DUALSENSE_PRODUCT_ID,
            state,
        }
    }

    #[test]
    fn identifies_sony_controllers_and_ignores_others() {
        assert_eq!(
            identify_sony_controller("DualSense Wireless Controller", "DualSense"),
            Some(("DualSense Wireless Controller", DUALSENSE_PRODUCT_ID))
        );
        assert_eq!(
            identify_sony_controller("DualSense Edge Wireless Controller", "DualSense"),
            Some((
                "DualSense Edge Wireless Controller",
                DUALSENSE_EDGE_PRODUCT_ID
            ))
        );
        assert_eq!(
            identify_sony_controller("DUALSHOCK 4 Wireless Controller", "DualShock 4"),
            Some(("DUALSHOCK 4 Wireless Controller", DUALSHOCK4_PRODUCT_ID))
        );
        assert_eq!(
            identify_sony_controller("Xbox Wireless Controller", "Xbox One"),
            None
        );
    }

    #[test]
    fn takeover_activates_when_gilrs_is_silent_and_stands_down_when_gilrs_is_live() {
        let mut tracker = TakeoverTracker::default();
        // Idle Bluetooth pad: not promoted yet.
        assert!(tracker.update(&[snap(1, false)], 0).is_empty());
        // First active frame: waiting for gilrs handshake.
        assert!(tracker.update(&[snap(1, true)], 0).is_empty());
        // Second active frame with gilrs still silent: promoted!
        let active = tracker.update(&[snap(1, true)], 0);
        assert!(active.contains(&1));
        // Stays active even when buttons are released.
        assert!(tracker.update(&[snap(1, false)], 0).contains(&1));
        // If gilrs starts delivering live input (e.g. USB-C plugged in), stand down.
        assert!(tracker.update(&[snap(1, true)], 1).is_empty());
    }

    #[test]
    fn takeover_caps_active_count_and_requires_consecutive_activity() {
        let mut tracker = TakeoverTracker::default();
        // Alternating active/idle/active never promotes.
        assert!(tracker.update(&[snap(1, true)], 0).is_empty());
        assert!(tracker.update(&[snap(1, false)], 0).is_empty());
        assert!(tracker.update(&[snap(1, true)], 0).is_empty());
        // With 1 live gilrs Sony pad and 2 snapshots, at most 1 may be promoted.
        let mut mixed = TakeoverTracker::default();
        let both = [snap(1, true), snap(2, true)];
        assert!(mixed.update(&both, 1).is_empty());
        assert_eq!(mixed.update(&both, 1).len(), 1);
    }

    #[test]
    fn diff_state_reports_only_changed_buttons_triggers_and_sticks() {
        let a = State::default();
        let mut b = a;
        b.buttons[1] = true; // Cross
        b.triggers[1] = 0.75; // R2
        b.sticks[0] = -0.8; // LeftStickX
        let (btns, axes) = diff_state(&a, &b);
        assert_eq!(
            btns,
            vec![
                (GamepadButton::South, 1.0),
                (GamepadButton::RightTrigger2, 0.75),
            ]
        );
        assert_eq!(axes, vec![(GamepadAxis::LeftStickX, -0.8)]);
    }

    #[test]
    fn takeover_trims_active_when_gilrs_joins_and_clamp_axis_maps_non_finite_to_zero() {
        let mut tracker = TakeoverTracker::default();
        let both = [snap(1, true), snap(2, true)];
        assert!(tracker.update(&both, 0).is_empty());
        assert_eq!(tracker.update(&both, 0).len(), 2);
        // One gilrs Sony pad starts reporting; prefer keeping the busy pad (2).
        let one_busy = [snap(1, false), snap(2, true)];
        let active = tracker.update(&one_busy, 1);
        assert_eq!(active, HashSet::from([2]));

        assert_eq!(clamp_axis(f32::NAN, -1.0, 1.0), 0.0);
        assert_eq!(clamp_axis(f32::INFINITY, 0.0, 1.0), 0.0);
        assert_eq!(clamp_axis(f32::NEG_INFINITY, -1.0, 1.0), 0.0);
        assert_eq!(clamp_axis(1.5, -1.0, 1.0), 1.0);
    }

    #[test]
    fn losing_focus_releases_held_inputs_and_resets_last_state() {
        let mut last = State::default();
        let mut held = State::default();
        held.buttons[1] = true; // Cross
        held.triggers[0] = 0.8; // L2
        held.sticks[0] = -0.9; // LeftStickX

        // While focused, held controls press normally.
        let (btns, axes) = step_pad_state(&mut last, &held, true).unwrap();
        assert_eq!(
            btns,
            vec![
                (GamepadButton::South, 1.0),
                (GamepadButton::LeftTrigger2, 0.8),
            ]
        );
        assert_eq!(axes, vec![(GamepadAxis::LeftStickX, -0.9)]);
        assert_eq!(last, held);

        // On focus loss, held controls release to neutral and last resets to default.
        let (btns, axes) = step_pad_state(&mut last, &held, false).unwrap();
        assert_eq!(
            btns,
            vec![
                (GamepadButton::South, 0.0),
                (GamepadButton::LeftTrigger2, 0.0),
            ]
        );
        assert_eq!(axes, vec![(GamepadAxis::LeftStickX, 0.0)]);
        assert_eq!(last, State::default());

        // Subsequent unfocused frames do not emit duplicate release events.
        assert_eq!(step_pad_state(&mut last, &held, false), None);

        // Regaining focus with inputs still held re-asserts them.
        let (btns, axes) = step_pad_state(&mut last, &held, true).unwrap();
        assert_eq!(
            btns,
            vec![
                (GamepadButton::South, 1.0),
                (GamepadButton::LeftTrigger2, 0.8),
            ]
        );
        assert_eq!(axes, vec![(GamepadAxis::LeftStickX, -0.9)]);
    }
}
