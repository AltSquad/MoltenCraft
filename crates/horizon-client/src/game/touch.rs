//! Bedrock Ore UI Touch Controls (Android / Mobile UI).
//!
//! In menus a finger acts as a pointer: a tap clicks, a vertical drag scrolls, a held or
//! sideways drag presses and drags; in inventories a hold acts as the right mouse button.
//!
//! In the world, touch controls follow `settings.touch_scheme`:
//! - `0` (Joystick + Aim): Crisp square Bedrock virtual thumbstick (floating anchor in the
//!   movement zone), center crosshair aim, and dedicated Attack / Use / Jump / Sneak buttons.
//! - `1` (Joystick + Tap): Virtual thumbstick + tap-to-interact / hold-to-break directly in
//!   the world, with Jump / Sneak / Sprint action buttons.
//! - `2` (Classic D-Pad + Tap): Classic Minecraft PE/Bedrock cross D-Pad (with diagonal
//!   support and swappable center Sneak/Jump) + tap-to-interact / hold-to-break.
//!
//! All controls respect `ore_ui::safe_insets_gui`, `settings.touch_button_scale`,
//! `settings.touch_opacity`, `settings.touch_left_handed`, `settings.touch_swap_jump_sneak`,
//! and `settings.touch_haptics`, and use crisp 0px Ore UI geometry + pixel-art icons.
use super::{Game, Screen};
use horizon_client::{
    event_loop,
    gamepad::{Button, PadState},
    hud::{HudAtlas, HudBatch},
    mobs::Species,
    ore_ui::{self, SafeInsets},
};
use std::time::{Duration, Instant};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalPosition,
    event::{
        DeviceId, ElementState, MouseButton, MouseScrollDelta, Touch as Contact, TouchPhase,
        WindowEvent,
    },
    event_loop::ActiveEventLoop,
    keyboard::KeyCode,
    window::WindowId,
};

/// A tap is shorter than this, a hold longer.
const TAP: Duration = Duration::from_millis(250);
/// Movement (GUI units) a tap or a hold may have in world gameplay.
const STILL: f32 = 6.0;
/// Movement (GUI units) before a menu touch starts scrolling instead of tapping.
const MENU_STILL: f32 = 14.0_f32;
/// View turn per GUI unit dragged, in mouse counts.
const LOOK: f64 = 2.4;
/// How long a tap's aim outlives the finger: its use click acts at the next tick.
const AIM_AFTER: Duration = Duration::from_millis(200);
/// Delay before hotbar hold-to-drop progress starts filling.
const DROP_START: Duration = Duration::from_millis(180);
/// Duration to fill the hotbar hold-to-drop bar from 0% to 100%.
const DROP_HOLD: Duration = Duration::from_millis(650);
/// Brief pulse duration to hold ShiftLeft when tapping Dismount (works local & remote).
const DISMOUNT_PULSE: Duration = Duration::from_millis(120);
/// Minimum jump hold window so even a quick 10ms tap is seen by the next 20 Hz tick.
const JUMP_PULSE: Duration = Duration::from_millis(90);

/// Top-center Bedrock HUD utility bar geometry constants (GUI pixels).
/// Total vertical footprint below `insets.top`: `4 + 22 = 26` GUI px (clears BossBar at +30px).
const TOP_BAR_Y_OFFSET: f32 = 4.0;
const TOP_BAR_BTN_W: f32 = 22.0;
const TOP_BAR_BTN_H: f32 = 22.0;
const TOP_BAR_GAP: f32 = 3.0;

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    /// Crosshair aim mode (`touch_scheme == 0`).
    #[default]
    Aim,
    /// Direct tap-in-world mode (`touch_scheme == 1 || touch_scheme == 2`).
    Tap,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scheme {
    /// `0`: Joystick + Crosshair Aim + Attack / Use / Jump / Sneak buttons.
    JoystickAim,
    /// `1`: Joystick + Tap-to-interact / Hold-to-break.
    JoystickTap,
    /// `2`: Classic Bedrock Cross D-Pad + Tap-to-interact / Hold-to-break.
    ClassicDpad,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DPadDir {
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

impl DPadDir {
    fn vector(self) -> [f32; 2] {
        const DIAG: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            DPadDir::Up => [0.0, 1.0],
            DPadDir::Down => [0.0, -1.0],
            DPadDir::Left => [-1.0, 0.0],
            DPadDir::Right => [1.0, 0.0],
            DPadDir::UpLeft => [-DIAG, DIAG],
            DPadDir::UpRight => [DIAG, DIAG],
            DPadDir::DownLeft => [-DIAG, -DIAG],
            DPadDir::DownRight => [DIAG, -DIAG],
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    /// The menu pointer: the button it holds down, or scrolling, or neither yet.
    Pointer {
        pressed: Option<MouseButton>,
        scrolling: bool,
    },
    /// Virtual thumbstick drag with floating anchor `(anchor_x, anchor_y)`.
    Stick {
        anchor: (f32, f32),
    },
    /// Classic D-Pad directional drag.
    DPad {
        dir: Option<DPadDir>,
    },
    /// Turning the view, and what a hold did once held still past a tap.
    Look {
        hold: Hold,
    },
    Key(Key),
    /// Holding a hotbar slot selects it and fills a drop bar to drop the stack.
    Hotbar {
        slot: usize,
        dropped: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hold {
    None,
    Attack,
    /// Food, a bow, a shield in hand: held in use while the finger stays.
    Use,
    /// Tap mode's hold on a mob: one use.
    Used,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Jump,
    Sneak,
    Sprint,
    Attack,
    Use,
    FlyUp,
    FlyDown,
    Dismount,
    SwapOffhand,
    PickBlock,
    Inventory,
    Pause,
    Chat,
    View,
    Lock,
    Players,
    ContextInteract,
}

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x: x.floor(),
            y: y.floor(),
            w: w.floor(),
            h: h.floor(),
        }
    }

    fn contains(self, at: (f32, f32), slop: f32) -> bool {
        ore_ui::rect_contains_slop(self.x, self.y, self.w, self.h, at.0, at.1, slop)
    }
}

#[derive(Clone, Copy)]
struct KeyBtn {
    key: Key,
    control_id: &'static str,
    rect: Rect,
    primary: bool,
}

fn control_id_for_key(key: Key) -> &'static str {
    match key {
        Key::Jump | Key::FlyUp => "jump",
        Key::Sneak | Key::FlyDown => "sneak",
        Key::Sprint => "sprint",
        Key::Attack => "attack",
        Key::Use => "use",
        Key::SwapOffhand => "offhand",
        Key::PickBlock => "pick",
        Key::Dismount => "dismount",
        Key::Inventory => "inventory",
        Key::ContextInteract => "interact",
        Key::Pause | Key::Chat | Key::View | Key::Lock | Key::Players => "top_bar",
    }
}

fn control_display_name(id: &str) -> &'static str {
    match id {
        "stick" => "Joystick",
        "dpad" => "D-Pad",
        "jump" => "Jump",
        "sneak" => "Sneak",
        "sprint" => "Sprint",
        "attack" => "Attack",
        "use" => "Use",
        "offhand" => "Offhand",
        "pick" => "Pick Block",
        "dismount" => "Dismount",
        "top_bar" => "Top Bar",
        "interact" => "Interact",
        "inventory" => "Inventory",
        _ => "Control",
    }
}

struct DPadLayout {
    origin_x: f32,
    origin_y: f32,
    tile: f32,
    gap: f32,
    up: Rect,
    down: Rect,
    left: Rect,
    right: Rect,
    up_left: Rect,
    up_right: Rect,
    down_left: Rect,
    down_right: Rect,
    center: Rect,
}

impl DPadLayout {
    fn hit_dir(&self, at: (f32, f32), include_diags: bool) -> Option<DPadDir> {
        if self.up.contains(at, 1.0) {
            Some(DPadDir::Up)
        } else if self.down.contains(at, 1.0) {
            Some(DPadDir::Down)
        } else if self.left.contains(at, 1.0) {
            Some(DPadDir::Left)
        } else if self.right.contains(at, 1.0) {
            Some(DPadDir::Right)
        } else if include_diags && self.up_left.contains(at, 1.0) {
            Some(DPadDir::UpLeft)
        } else if include_diags && self.up_right.contains(at, 1.0) {
            Some(DPadDir::UpRight)
        } else if include_diags && self.down_left.contains(at, 1.0) {
            Some(DPadDir::DownLeft)
        } else if include_diags && self.down_right.contains(at, 1.0) {
            Some(DPadDir::DownRight)
        } else {
            None
        }
    }

    fn bounds(&self) -> Rect {
        let total = self.tile * 3.0 + self.gap * 2.0;
        Rect::new(self.origin_x, self.origin_y, total, total)
    }
}

struct StickLayout {
    rest: (f32, f32),
    base_half: f32,
    knob_half: f32,
    reach: f32,
}

impl StickLayout {
    fn bounds(&self) -> Rect {
        Rect::new(
            self.rest.0 - self.base_half,
            self.rest.1 - self.base_half,
            self.base_half * 2.0_f32,
            self.base_half * 2.0_f32,
        )
    }
}

struct TouchLayout {
    insets: SafeInsets,
    scheme: Scheme,
    buttons: Vec<KeyBtn>,
    top_bar: Rect,
    hotbar: Rect,
    stick: Option<StickLayout>,
    dpad: Option<DPadLayout>,
    context_label: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorAction {
    SizeDown,
    SizeUp,
    ResetSelected,
    ResetAll,
    SaveDone,
}

#[derive(Default)]
struct TouchEditor {
    active: bool,
    selected: Option<&'static str>,
    drag_finger: Option<u64>,
    drag_start: (f32, f32),
    drag_origin_offset: (f32, f32),
    toolbar_press: Option<(u64, EditorAction)>,
}

impl TouchEditor {
    fn close(&mut self) {
        self.active = false;
        self.drag_finger = None;
        self.toolbar_press = None;
    }
}

struct EditorToolbar {
    panel: Rect,
    buttons: [(Rect, EditorAction, &'static str); 5],
}

impl EditorToolbar {
    fn layout(w: f32, h: f32, insets: SafeInsets) -> Self {
        let left = insets.left;
        let right = (w - insets.right).max(left);
        let top = insets.top;
        let bottom = (h - insets.bottom).max(top);
        let usable_w = (right - left).max(1.0_f32);
        let panel_w = (usable_w - 16.0_f32)
            .clamp(210.0_f32, 340.0_f32)
            .min(usable_w)
            .floor();
        let panel_h = 44.0_f32;
        let panel_x = ((left + right - panel_w) * 0.5_f32).floor();
        let panel_y = (top + 32.0_f32)
            .min((bottom - panel_h - 4.0_f32).max(top))
            .floor();
        let panel = Rect::new(panel_x, panel_y, panel_w, panel_h);

        let pad = 5.0_f32;
        let gap = 3.0_f32;
        let by = panel.y + 19.0_f32;
        let bh = 20.0_f32;
        let inner_w = (panel.w - pad * 2.0_f32).max(80.0_f32);
        let avail_w = (inner_w - gap * 4.0_f32).max(50.0_f32);
        let compact = panel_w < 268.0_f32;
        let specs: [(EditorAction, &'static str, f32); 5] = [
            (EditorAction::SizeDown, "Size -", 1.0_f32),
            (EditorAction::SizeUp, "Size +", 1.0_f32),
            (EditorAction::ResetSelected, "Reset", 0.95_f32),
            (
                EditorAction::ResetAll,
                if compact { "All" } else { "Reset All" },
                if compact { 0.85_f32 } else { 1.25_f32 },
            ),
            (
                EditorAction::SaveDone,
                if compact { "Done" } else { "Save & Done" },
                if compact { 1.15_f32 } else { 1.45_f32 },
            ),
        ];
        let total_weight: f32 = specs.iter().map(|(_, _, wt)| *wt).sum();
        let mut bx = panel.x + pad;
        let mut out = [(Rect::new(0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32), EditorAction::SaveDone, ""); 5];
        for (idx, (act, label, wt)) in specs.into_iter().enumerate() {
            let bw = if idx == 4 {
                (panel.x + panel.w - pad - bx).max(24.0_f32).floor()
            } else {
                (avail_w * (wt / total_weight)).floor().max(24.0_f32)
            };
            out[idx] = (Rect::new(bx, by, bw, bh), act, label);
            bx += bw + gap;
        }
        Self { panel, buttons: out }
    }

    fn hit(&self, at: (f32, f32)) -> Option<EditorAction> {
        for (rect, act, _) in self.buttons {
            if rect.contains(at, 1.5_f32) {
                return Some(act);
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
struct Finger {
    id: u64,
    device: DeviceId,
    role: Role,
    /// Where it went down and where it is, in GUI units.
    start: (f32, f32),
    at: (f32, f32),
    down: Instant,
    /// The farthest it got from `start`.
    moved: f32,
}

pub(super) struct Touch {
    /// Touch input has been observed (or Android default): shows overlay & drives virtual pad.
    active: bool,
    /// Retained for compatibility; derived live from `settings.touch_scheme`.
    #[allow(dead_code)]
    mode: Mode,
    fingers: Vec<Finger>,
    /// Buttons pressed for one poll (a tap, the back key).
    pulses: Vec<Button>,
    /// The use and attack triggers, pulled for one poll by a tap.
    use_pulse: bool,
    attack_pulse: bool,
    /// Tap mode's last aim (GUI units) and until when a lifted finger's still counts.
    aim: Option<((f32, f32), Instant)>,
    /// The last frame's field of view (degrees, vertical) and GUI size, for aiming.
    pub(super) fov: f32,
    gui: (f32, f32),
    /// The soft keyboard is shown (`soft_keyboard.rs`, Android only).
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) keyboard: bool,
    /// The touchscreen, for the key events the soft keyboard's text becomes.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) device: Option<DeviceId>,
    /// The span between two pinching fingers at the last move (GUI units).
    pinch: Option<f32>,
    /// A tap in a menu ended: the soft keyboard opens if it left a text field focused.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) tapped: bool,
    /// True while touch injected a non-default `PadState` on the previous frame.
    injected_pad: bool,
    /// True while the Fly Down button is actively holding `ShiftLeft`.
    fly_down_held: bool,
    /// Brief ShiftLeft pulse window triggered by tapping the Dismount button.
    dismount_until: Option<Instant>,
    /// Brief Jump hold window so quick taps always register on the next 20 Hz tick.
    jump_until: Option<Instant>,
    /// Player list (`Tab`) toggle state driven by the top-bar Players icon.
    player_list: bool,
    /// Interactive "Customize Controls" layout editor state.
    editor: TouchEditor,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            active: cfg!(target_os = "android"),
            mode: Mode::Aim,
            fingers: Vec::new(),
            pulses: Vec::new(),
            use_pulse: false,
            attack_pulse: false,
            aim: None,
            fov: 0.0,
            gui: (0.0, 0.0),
            keyboard: false,
            device: None,
            pinch: None,
            tapped: false,
            injected_pad: false,
            fly_down_held: false,
            dismount_until: None,
            jump_until: None,
            player_list: false,
            editor: TouchEditor::default(),
        }
    }
}

impl Game<'_> {
    /// Active Bedrock touch control scheme from `settings.touch_scheme`.
    fn touch_scheme(&self) -> Scheme {
        match self.settings.touch_scheme {
            1 => Scheme::JoystickTap,
            2 => Scheme::ClassicDpad,
            _ => Scheme::JoystickAim,
        }
    }

    fn touch_is_tap_mode(&self) -> bool {
        self.touch_scheme() != Scheme::JoystickAim
    }

    fn touch_haptic(&self, ms: u32) {
        if self.settings.touch_haptics && ms > 0 {
            event_loop::vibrate(ms);
        }
    }

    /// The pad's menu checks, plus the prompts over the world.
    fn touch_in_menu(&self) -> bool {
        self.pad_in_menu()
            || self.dialog_open()
            || self.server_packs.prompt.is_some()
            || self.link_prompt.is_some()
    }

    /// Tap modes (`1` and `2`) hide the center crosshair while touch controls are active.
    pub(super) fn touch_hides_crosshair(&self) -> bool {
        self.touch_active() && self.touch_is_tap_mode()
    }

    /// Touch controls are active immediately on Android or when mobile UI / touch mode is on.
    pub(super) fn touch_active(&self) -> bool {
        self.touch.active || cfg!(target_os = "android") || ore_ui::mobile_ui_active()
    }

    /// True when any inventory, creative, container, workstation, or mount screen is open.
    fn touch_in_container(&self) -> bool {
        matches!(self.screen, Screen::Inventory | Screen::Creative)
            || self.container.is_some()
            || self.station.is_some()
            || self.mount_menu.opened_mob().is_some()
    }

    /// Apply a control's saved custom offset and scale, safely clamped inside `SafeInsets`.
    fn place_custom_rect(
        &self,
        id: &str,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        safe_min: (f32, f32),
        safe_max: (f32, f32),
    ) -> Rect {
        let scale = self.settings.touch_scale_for(id);
        let (dx, dy) = self.settings.touch_offset(id);
        let max_w = (safe_max.0 - safe_min.0).max(14.0_f32);
        let max_h = (safe_max.1 - safe_min.1).max(14.0_f32);
        let nw = (w * scale).round().clamp(14.0_f32, max_w);
        let nh = (h * scale).round().clamp(14.0_f32, max_h);
        let cx = x + w * 0.5_f32 + dx;
        let cy = y + h * 0.5_f32 + dy;
        let max_x = (safe_max.0 - nw).max(safe_min.0);
        let max_y = (safe_max.1 - nh).max(safe_min.1);
        let rx = (cx - nw * 0.5_f32).clamp(safe_min.0, max_x);
        let ry = (cy - nh * 0.5_f32).clamp(safe_min.1, max_y);
        Rect::new(rx, ry, nw, nh)
    }

    /// Compute the deterministic layout for all touch controls inside `SafeInsets`.
    fn touch_layout(&self, batch: &HudBatch) -> TouchLayout {
        let (w, h) = (batch.width, batch.height);
        let insets = ore_ui::safe_insets_gui(batch.scale);
        let left = insets.left;
        let right = (w - insets.right).max(left);
        let top = insets.top;
        let bottom = (h - insets.bottom).max(top);
        let usable_w = (right - left).max(1.0_f32);
        let usable_h = (bottom - top).max(1.0_f32);
        let safe_min = (left, top);
        let safe_max = (right, bottom);

        let editor = self.touch.editor.active;
        let scheme = self.touch_scheme();
        let left_handed = self.settings.touch_left_handed;
        let swap_js = self.settings.touch_swap_jump_sneak;
        let user_scale = if self.settings.touch_button_scale.is_finite() {
            self.settings.touch_button_scale.clamp(0.6_f32, 1.5_f32)
        } else {
            1.0_f32
        };
        let fit_scale = (usable_w / 440.0_f32).min(usable_h / 220.0_f32).clamp(0.65_f32, 1.25_f32);
        let sc = (user_scale * fit_scale).clamp(0.6_f32, 1.5_f32);

        let flying = self.player.as_ref().is_some_and(|p| p.flying);
        let riding = self.riding.is_some();
        let spectator = self.spectator();
        let hide_for_spectator = spectator && !editor;
        let context_label = if !hide_for_spectator && self.player.is_some() {
            self.context_interact_label().or(if editor { Some("Interact") } else { None })
        } else {
            None
        };

        let edge_x = 8.0_f32;
        let edge_y = 8.0_f32;

        // Helper: place a rectangle on the action side (`on_right_normal = true`) or movement
        // side (`false`), automatically mirrored when `left_handed` is enabled.
        let side_x = |offset: f32, bw: f32, on_right_normal: bool| -> f32 {
            let on_right = on_right_normal ^ left_handed;
            if on_right {
                (right - edge_x - offset - bw).floor()
            } else {
                (left + edge_x + offset).floor()
            }
        };

        let mut buttons = Vec::with_capacity(18);
        let make_custom = |key: Key, x: f32, y: f32, bw: f32, bh: f32, primary: bool| -> KeyBtn {
            let id = control_id_for_key(key);
            let rect = self.place_custom_rect(id, x, y, bw, bh, safe_min, safe_max);
            KeyBtn {
                key,
                control_id: id,
                rect,
                primary,
            }
        };

        // 1. Compact Top-Center Bedrock HUD Utility Bar (moves & scales as `"top_bar"`).
        let top_keys: &[Key] = if self.settings.touch_top_button == 5 {
            &[Key::Pause, Key::Chat, Key::View, Key::Lock]
        } else {
            &[Key::Pause, Key::Chat, Key::View, Key::Lock, Key::Players]
        };
        let tb_scale = self.settings.touch_scale_for("top_bar");
        let (tb_dx, tb_dy) = self.settings.touch_offset("top_bar");
        let tb_btn_w = (TOP_BAR_BTN_W * tb_scale).round().clamp(16.0_f32, 34.0_f32);
        let tb_btn_h = (TOP_BAR_BTN_H * tb_scale).round().clamp(16.0_f32, 34.0_f32);
        let tb_gap = (TOP_BAR_GAP * tb_scale).round().clamp(2.0_f32, 6.0_f32);
        let bar_w = top_keys.len() as f32 * tb_btn_w + (top_keys.len() as f32 - 1.0_f32) * tb_gap;
        let def_bar_cx = (left + right) * 0.5_f32;
        let def_bar_cy = top + TOP_BAR_Y_OFFSET + TOP_BAR_BTN_H * 0.5_f32;
        let bar_x = (def_bar_cx + tb_dx - bar_w * 0.5_f32)
            .clamp(left, (right - bar_w).max(left))
            .floor();
        let bar_y = (def_bar_cy + tb_dy - tb_btn_h * 0.5_f32)
            .clamp(top, (bottom - tb_btn_h).max(top))
            .floor();
        let top_bar = Rect::new(bar_x, bar_y, bar_w, tb_btn_h);
        for (i, &key) in top_keys.iter().enumerate() {
            let x = bar_x + i as f32 * (tb_btn_w + tb_gap);
            buttons.push(KeyBtn {
                key,
                control_id: "top_bar",
                rect: Rect::new(x, bar_y, tb_btn_w, tb_btn_h),
                primary: false,
            });
        }

        // 2. Hotbar hit region & Inventory (`...`) button right beside the hotbar.
        let hb_w = 182.0_f32;
        let hb_h = 22.0_f32;
        let hb_x = (w * 0.5_f32 - 91.0_f32).floor();
        let hb_y = (bottom - hb_h).floor();
        let hotbar = Rect::new(hb_x, hb_y, hb_w, hb_h);

        if !hide_for_spectator {
            let inv_size = 22.0_f32;
            // Place opposite the offhand slot (`main_hand_left == false` => offhand on left).
            let inv_x = if !self.settings.main_hand_left {
                hb_x + hb_w + 3.0_f32
            } else {
                hb_x - inv_size - 3.0_f32
            };
            buttons.push(make_custom(Key::Inventory, inv_x, hb_y, inv_size, inv_size, false));
        }

        // 3. Context Interact Pill centered above hotbar.
        if let Some(label) = context_label {
            let tw = HudBatch::text_width(&self.gui.atlas, label);
            let pill_w = (tw + 18.0_f32).max(52.0_f32).ceil();
            let pill_h = 18.0_f32;
            let clear_above = if self.settings.ui_profile == 0 {
                50.0_f32
            } else {
                64.0_f32
            };
            let pill_x = ((w - pill_w) * 0.5_f32).floor();
            let pill_y = (bottom - clear_above).max(top + 32.0_f32).floor();
            buttons.push(make_custom(Key::ContextInteract, pill_x, pill_y, pill_w, pill_h, true));
        }

        // 4. Movement Controls (Joystick for schemes 0 & 1, Classic D-Pad for scheme 2).
        let big = (34.0_f32 * sc).round().clamp(24.0_f32, 46.0_f32);
        let med = (28.0_f32 * sc).round().clamp(20.0_f32, 38.0_f32);
        let sml = (22.0_f32 * sc).round().clamp(18.0_f32, 30.0_f32);
        let sp = (5.0_f32 * sc).round().clamp(3.0_f32, 7.0_f32);

        let (stick, dpad) = match scheme {
            Scheme::JoystickAim | Scheme::JoystickTap => {
                let def_base_half = (27.0_f32 * sc).round().clamp(18.0_f32, 38.0_f32);
                let st_scale = self.settings.touch_scale_for("stick");
                let (st_dx, st_dy) = self.settings.touch_offset("stick");
                let base_half = (27.0_f32 * sc * st_scale).round().clamp(14.0_f32, 54.0_f32);
                let knob_half = (11.0_f32 * sc * st_scale).round().clamp(6.0_f32, 22.0_f32);
                let reach = (base_half - knob_half * 0.35_f32).max(10.0_f32);
                let def_rest_x = if !left_handed {
                    left + edge_x + 4.0_f32 + def_base_half
                } else {
                    right - edge_x - 4.0_f32 - def_base_half
                };
                let def_rest_y = bottom - edge_y - 8.0_f32 - def_base_half;
                let rest_min_x = left + base_half + 2.0_f32;
                let rest_max_x = (right - base_half - 2.0_f32).max(rest_min_x);
                let rest_min_y = top + base_half + 2.0_f32;
                let rest_max_y = (bottom - base_half - 2.0_f32).max(rest_min_y);
                let rest_x = (def_rest_x + st_dx).clamp(rest_min_x, rest_max_x).floor();
                let rest_y = (def_rest_y + st_dy).clamp(rest_min_y, rest_max_y).floor();
                // Sprint toggle sits cleanly above the default joystick position on the movement side.
                if !hide_for_spectator && (!riding || editor) {
                    let sprint_x = side_x(4.0_f32, sml, false);
                    let sprint_y = (def_rest_y - def_base_half - sp - sml).max(top + 34.0_f32);
                    buttons.push(make_custom(Key::Sprint, sprint_x, sprint_y, sml, sml, false));
                }
                (
                    Some(StickLayout {
                        rest: (rest_x, rest_y),
                        base_half,
                        knob_half,
                        reach,
                    }),
                    None,
                )
            }
            Scheme::ClassicDpad => {
                let def_tile = (25.0_f32 * sc).round().clamp(18.0_f32, 36.0_f32);
                let gap = 2.0_f32;
                let def_total = def_tile * 3.0_f32 + gap * 2.0_f32;
                let def_ox = side_x(4.0_f32, def_total, false);
                let def_oy = (bottom - edge_y - 4.0_f32 - def_total)
                    .max(top + 34.0_f32)
                    .floor();

                let dp_scale = self.settings.touch_scale_for("dpad");
                let (dp_dx, dp_dy) = self.settings.touch_offset("dpad");
                let tile = (25.0_f32 * sc * dp_scale).round().clamp(14.0_f32, 48.0_f32);
                let total = tile * 3.0_f32 + gap * 2.0_f32;
                let def_cx = def_ox + def_total * 0.5_f32;
                let def_cy = def_oy + def_total * 0.5_f32;
                let ox = (def_cx + dp_dx - total * 0.5_f32)
                    .clamp(left, (right - total).max(left))
                    .floor();
                let oy = (def_cy + dp_dy - total * 0.5_f32)
                    .clamp(top, (bottom - total).max(top))
                    .floor();
                let cell = |cx: f32, cy: f32| {
                    Rect::new(ox + cx * (tile + gap), oy + cy * (tile + gap), tile, tile)
                };
                let dpad_layout = DPadLayout {
                    origin_x: ox,
                    origin_y: oy,
                    tile,
                    gap,
                    up: cell(1.0_f32, 0.0_f32),
                    down: cell(1.0_f32, 2.0_f32),
                    left: cell(0.0_f32, 1.0_f32),
                    right: cell(2.0_f32, 1.0_f32),
                    up_left: cell(0.0_f32, 0.0_f32),
                    up_right: cell(2.0_f32, 0.0_f32),
                    down_left: cell(0.0_f32, 2.0_f32),
                    down_right: cell(2.0_f32, 2.0_f32),
                    center: cell(1.0_f32, 1.0_f32),
                };
                // Center tile is Sneak (or Jump when `swap_jump_sneak` is enabled) and stays locked to `"dpad"`.
                if !flying && !riding {
                    let center_key = if swap_js { Key::Jump } else { Key::Sneak };
                    buttons.push(KeyBtn {
                        key: center_key,
                        control_id: "dpad",
                        rect: dpad_layout.center,
                        primary: false,
                    });
                }
                (None, Some(dpad_layout))
            }
        };

        // 5. Action Cluster (right side normally, mirrored to left when `left_handed`).
        let outer_offset = 4.0_f32;
        let inner_offset = outer_offset + big + sp;
        let bottom_y = bottom - edge_y - 6.0_f32;
        let mut cluster_top = bottom_y;
        let mut has_dismount = false;

        if flying {
            // Flying: Fly Up & Fly Down stacked in the outer column (like Bedrock).
            let down_y = bottom_y - med;
            let up_y = down_y - sp - big;
            buttons.push(make_custom(Key::FlyDown, side_x(outer_offset, big, true), down_y, big, med, false));
            buttons.push(make_custom(Key::FlyUp, side_x(outer_offset, big, true), up_y, big, big, false));
            cluster_top = up_y;
            if scheme == Scheme::JoystickAim && !hide_for_spectator {
                let use_y = bottom_y - med;
                let atk_y = use_y - sp - big - 4.0_f32;
                buttons.push(make_custom(Key::Use, side_x(inner_offset, med, true), use_y, med, med, false));
                buttons.push(make_custom(Key::Attack, side_x(inner_offset, big, true), atk_y, big, big, true));
                cluster_top = cluster_top.min(atk_y);
            }
        } else if riding {
            // Riding: Jump (mount jump/dash) + prominent Dismount button.
            let jump_y = bottom_y - big;
            let dismount_y = jump_y - sp - med;
            buttons.push(make_custom(Key::Jump, side_x(outer_offset, big, true), jump_y, big, big, false));
            buttons.push(make_custom(Key::Dismount, side_x(outer_offset, med, true), dismount_y, med, med, false));
            has_dismount = true;
            cluster_top = dismount_y;
            if scheme == Scheme::JoystickAim && !hide_for_spectator {
                let use_y = bottom_y - med;
                let atk_y = use_y - sp - big - 4.0_f32;
                buttons.push(make_custom(Key::Use, side_x(inner_offset, med, true), use_y, med, med, false));
                buttons.push(make_custom(Key::Attack, side_x(inner_offset, big, true), atk_y, big, big, true));
                cluster_top = cluster_top.min(atk_y);
            }
        } else {
            // On foot: scheme-specific action buttons.
            match scheme {
                Scheme::JoystickAim => {
                    let bottom_key = if swap_js { Key::Sneak } else { Key::Jump };
                    let upper_key = if swap_js { Key::Jump } else { Key::Sneak };
                    let b_y = bottom_y - big;
                    let u_y = b_y - sp - med;
                    buttons.push(make_custom(bottom_key, side_x(outer_offset, big, true), b_y, big, big, false));
                    buttons.push(make_custom(upper_key, side_x(outer_offset, med, true), u_y, med, med, false));
                    cluster_top = u_y;
                    if !hide_for_spectator {
                        let use_y = bottom_y - med;
                        let atk_y = use_y - sp - big - 4.0_f32;
                        buttons.push(make_custom(Key::Use, side_x(inner_offset, med, true), use_y, med, med, false));
                        buttons.push(make_custom(Key::Attack, side_x(inner_offset, big, true), atk_y, big, big, true));
                        cluster_top = cluster_top.min(atk_y);
                    }
                }
                Scheme::JoystickTap => {
                    let bottom_key = if swap_js { Key::Sneak } else { Key::Jump };
                    let upper_key = if swap_js { Key::Jump } else { Key::Sneak };
                    let b_y = bottom_y - big;
                    let u_y = b_y - sp - med;
                    buttons.push(make_custom(bottom_key, side_x(outer_offset, big, true), b_y, big, big, false));
                    buttons.push(make_custom(upper_key, side_x(outer_offset, med, true), u_y, med, med, false));
                    cluster_top = u_y;
                }
                Scheme::ClassicDpad => {
                    // Jump on right (swapped with D-Pad center Sneak if `swap_jump_sneak`).
                    let right_key = if swap_js { Key::Sneak } else { Key::Jump };
                    let b_y = bottom_y - big;
                    let u_y = b_y - sp - med;
                    buttons.push(make_custom(right_key, side_x(outer_offset, big, true), b_y, big, big, false));
                    if !hide_for_spectator {
                        buttons.push(make_custom(Key::Sprint, side_x(outer_offset, med, true), u_y, med, med, false));
                        cluster_top = u_y;
                    } else {
                        cluster_top = b_y;
                    }
                }
            }
        }

        // 6. Compact Gameplay Utility Buttons above the action cluster: Swap Offhand, Pick Block,
        // and (in editor mode when not riding) Dismount so conditional controls can be placed too.
        if !hide_for_spectator {
            let util_y = (cluster_top - sp - sml).max(top + 34.0_f32).floor();
            buttons.push(make_custom(
                Key::SwapOffhand,
                side_x(outer_offset, sml, true),
                util_y,
                sml,
                sml,
                false,
            ));
            if editor || self.creative || self.pick().is_some() {
                let pick_offset = outer_offset + sml + 4.0_f32;
                buttons.push(make_custom(
                    Key::PickBlock,
                    side_x(pick_offset, sml, true),
                    util_y,
                    sml,
                    sml,
                    false,
                ));
            }
            if editor && !has_dismount {
                let dismount_offset = outer_offset + (sml + 4.0_f32) * 2.0_f32;
                buttons.push(make_custom(
                    Key::Dismount,
                    side_x(dismount_offset, sml, true),
                    util_y,
                    sml,
                    sml,
                    false,
                ));
            }
        }

        TouchLayout {
            insets,
            scheme,
            buttons,
            top_bar,
            hotbar,
            stick,
            dpad,
            context_label,
        }
    }

    /// Detect a contextual Bedrock interact prompt (Mount, Board, Ride, Trade, Shear, Milk,
    /// Fish, Reel, Sit/Stand, Tame, Open, Sleep, Edit, Use) for the current crosshair target.
    fn context_interact_label(&self) -> Option<&'static str> {
        if self.hook.is_some() {
            return Some("Reel");
        }
        let held_item = self.held().map(|s| &*s.item);
        if held_item == Some("minecraft:fishing_rod") {
            return Some("Fish");
        }
        if self.riding.is_none() {
            if let Some((i, d)) = self.boat_hit()
                && self.before_block(d)
            {
                if self.boats[i].chest && self.keys.contains(&KeyCode::ShiftLeft) {
                    return Some("Open");
                }
                return Some("Board");
            }
            if let Some((_, d)) = self.cart_hit()
                && self.before_block(d)
            {
                return Some("Ride");
            }
        }
        if let Some((i, d)) = self.mob_hit()
            && self.before_block(d)
        {
            let m = &self.mobs[i];
            match m.species() {
                Species::Villager | Species::WanderingTrader => return Some("Trade"),
                Species::Sheep if !m.extra.sheared && held_item == Some("minecraft:shears") => {
                    return Some("Shear");
                }
                Species::Mooshroom | Species::SnowGolem | Species::Bogged
                    if held_item == Some("minecraft:shears") =>
                {
                    return Some("Shear");
                }
                Species::Cow | Species::Mooshroom | Species::Goat
                    if held_item == Some("minecraft:bucket") =>
                {
                    return Some("Milk");
                }
                Species::Horse
                | Species::Donkey
                | Species::Mule
                | Species::Llama
                | Species::TraderLlama
                | Species::Camel
                | Species::CamelHusk
                | Species::SkeletonHorse
                | Species::ZombieHorse
                | Species::HappyGhast
                | Species::Nautilus
                | Species::ZombieNautilus
                    if !m.is_baby() && self.riding.is_none() =>
                {
                    return Some("Mount");
                }
                Species::Pig | Species::Strider
                    if m.extra.saddled && !m.is_baby() && self.riding.is_none() =>
                {
                    return Some("Ride");
                }
                Species::Wolf | Species::Cat | Species::Parrot => {
                    if m.extra.tame || m.extra.owner.is_some() {
                        return Some(if m.extra.sitting { "Stand" } else { "Sit" });
                    }
                    let tame_item = match m.species() {
                        Species::Wolf => held_item == Some("minecraft:bone"),
                        Species::Cat => matches!(
                            held_item,
                            Some("minecraft:cod" | "minecraft:salmon")
                        ),
                        Species::Parrot => matches!(
                            held_item,
                            Some(
                                "minecraft:wheat_seeds"
                                    | "minecraft:melon_seeds"
                                    | "minecraft:pumpkin_seeds"
                                    | "minecraft:beetroot_seeds"
                                    | "minecraft:torchflower_seeds"
                                    | "minecraft:pitcher_pod"
                            )
                        ),
                        _ => false,
                    };
                    if tame_item {
                        return Some("Tame");
                    }
                }
                Species::Allay if held_item.is_some() => return Some("Give"),
                _ => {}
            }
        }
        if let Some(hit) = self.pick() {
            let state = self.world.block(hit.pos[0], hit.pos[1], hit.pos[2]);
            let raw = &*self.res.facts().get(state).name;
            let name = raw.strip_prefix("minecraft:").unwrap_or(raw);
            if matches!(
                name,
                "chest"
                    | "trapped_chest"
                    | "ender_chest"
                    | "barrel"
                    | "crafting_table"
                    | "furnace"
                    | "blast_furnace"
                    | "smoker"
                    | "enchanting_table"
                    | "anvil"
                    | "chipped_anvil"
                    | "damaged_anvil"
                    | "grindstone"
                    | "loom"
                    | "cartography_table"
                    | "smithing_table"
                    | "stonecutter"
                    | "brewing_stand"
                    | "beacon"
                    | "hopper"
                    | "dropper"
                    | "dispenser"
                    | "crafter"
                    | "lectern"
            ) || name.ends_with("shulker_box")
                || name.ends_with("_door")
                || name.ends_with("_trapdoor")
                || name.ends_with("_fence_gate")
            {
                return Some("Open");
            }
            if name.ends_with("_bed") {
                return Some("Sleep");
            }
            if name.ends_with("_sign") {
                return Some("Edit");
            }
            if matches!(
                name,
                "lever" | "bell" | "jukebox" | "note_block" | "composter" | "respawn_anchor"
            ) || name.ends_with("_button")
            {
                return Some("Use");
            }
        }
        None
    }

    pub(super) fn touch_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, t: Contact) {
        let Some(batch) = self.gui_scale() else {
            return;
        };
        self.touch.active = true;
        ore_ui::set_touch_active(true);
        self.touch.device = Some(t.device_id);
        self.touch.mode = if self.touch_is_tap_mode() {
            Mode::Tap
        } else {
            Mode::Aim
        };
        // A finger is a mouse in menus: no controller cursor or controller keyboard.
        self.pad.in_use = false;
        self.last_input = Instant::now();
        let at = (
            t.location.x as f32 / batch.scale,
            t.location.y as f32 / batch.scale,
        );
        if self.touch.editor.active {
            self.touch_editor_event(t, at, &batch);
            return;
        }
        let inventory = self.touch_in_container();
        match t.phase {
            TouchPhase::Started => {
                // Allow tapping the top-center bar area to restore HUD when hidden via F1.
                if !self.touch_in_menu()
                    && self.ui.hide_gui
                    && at.1 <= batch.safe_insets().top + 40.0_f32
                    && (at.0 - batch.width * 0.5_f32).abs() <= 72.0_f32
                {
                    self.toggle_hide_gui();
                    self.touch_haptic(12);
                    return;
                }
                let role = if self.touch_in_menu() {
                    self.pointer_move(event_loop, id, t.device_id, at, &batch);
                    ore_ui::set_pointer_down(true, at.0, at.1);
                    Role::Pointer {
                        pressed: None,
                        scrolling: false,
                    }
                } else {
                    self.world_role(at, &batch)
                };
                match role {
                    Role::Key(Key::Sneak) => {
                        self.touch_toggle(KeyCode::ShiftLeft);
                        self.touch_haptic(16);
                    }
                    Role::Key(Key::Sprint) => {
                        self.touch_toggle(KeyCode::ControlLeft);
                        self.touch_haptic(16);
                    }
                    Role::Key(Key::Jump) | Role::Key(Key::FlyUp) => {
                        self.touch.jump_until = Some(Instant::now() + JUMP_PULSE);
                        self.touch.pulses.push(Button::South);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::FlyDown) => {
                        self.touch.fly_down_held = true;
                        self.keys.insert(KeyCode::ShiftLeft);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::Dismount) => {
                        self.touch.dismount_until = Some(Instant::now() + DISMOUNT_PULSE);
                        self.keys.insert(KeyCode::ShiftLeft);
                        self.touch_haptic(16);
                    }
                    Role::Key(Key::Attack) => {
                        self.touch.attack_pulse = true;
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::Use) => {
                        self.touch.use_pulse = true;
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::ContextInteract) => {
                        if self.touch_is_tap_mode() {
                            self.touch.aim = Some((
                                (batch.width * 0.5, batch.height * 0.5),
                                Instant::now() + AIM_AFTER,
                            ));
                        }
                        self.touch.use_pulse = true;
                        self.touch_haptic(14);
                    }
                    Role::Key(Key::SwapOffhand) => {
                        self.touch_key(KeyCode::KeyF);
                        self.touch_haptic(14);
                    }
                    Role::Key(Key::PickBlock) => {
                        let _ = self.play_mouse(MouseButton::Middle, true);
                        let _ = self.play_mouse(MouseButton::Middle, false);
                        self.touch_haptic(14);
                    }
                    Role::Key(Key::Inventory) => {
                        self.touch_key(KeyCode::KeyE);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::Pause) => {
                        self.touch.pulses.push(Button::Start);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::View) => {
                        self.touch_key(KeyCode::F5);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::Chat) => {
                        self.touch_key(KeyCode::KeyT);
                        self.touch_haptic(12);
                    }
                    Role::Key(Key::Lock) => {
                        self.toggle_shift_lock();
                        self.touch_haptic(16);
                    }
                    Role::Key(Key::Players) => {
                        match self.settings.touch_top_button {
                            0 => {
                                self.touch.player_list = !self.touch.player_list;
                                if self.touch.player_list {
                                    self.keys.insert(KeyCode::Tab);
                                } else {
                                    self.keys.remove(&KeyCode::Tab);
                                }
                            }
                            1 => {
                                self.debug = !self.debug;
                            }
                            2 => {
                                self.take_screenshot();
                            }
                            3 => {
                                self.toggle_hide_gui();
                            }
                            4 => {
                                self.touch_key(KeyCode::KeyQ);
                            }
                            _ => {}
                        }
                        self.touch_haptic(12);
                    }
                    Role::Hotbar { slot, .. } => {
                        self.selected = slot;
                    }
                    _ => {}
                }
                if matches!(role, Role::Look { .. }) && self.touch_is_tap_mode() {
                    self.touch.aim = Some((at, Instant::now() + AIM_AFTER));
                }
                self.touch.fingers.retain(|f| f.id != t.id);
                self.touch.fingers.push(Finger {
                    id: t.id,
                    device: t.device_id,
                    role,
                    start: at,
                    at,
                    down: Instant::now(),
                    moved: 0.0,
                });
            }
            TouchPhase::Moved => {
                let Some(i) = self.touch.fingers.iter().position(|f| f.id == t.id) else {
                    return;
                };
                let mut f = self.touch.fingers[i];
                let (dx, dy) = (at.0 - f.at.0, at.1 - f.at.1);
                f.at = at;
                f.moved = f.moved.max(distance(f.start, at));
                match &mut f.role {
                    Role::Pointer { pressed, scrolling } => {
                        ore_ui::update_pointer_pos(at.0, at.1);
                        let was_scrolling = *scrolling;
                        let (sx, sy) = (at.0 - f.start.0, at.1 - f.start.1);
                        // The creative grid scrolls under the finger, as a list does;
                        // open containers/workstations/mounts keep left-button drags intact;
                        // the advancement tree pans in 2D via left-button drag.
                        let grid =
                            self.screen == Screen::Creative && in_creative_grid(f.start, &batch);
                        let pan_2d = self.screen == Screen::Advancements;
                        let scroll_eligible = grid || (!inventory && !pan_2d);
                        if pressed.is_none() && !*scrolling {
                            if scroll_eligible {
                                if f.moved > MENU_STILL && sy.abs() > sx.abs() * 1.25_f32 {
                                    *scrolling = true;
                                } else if (f.moved > STILL && sx.abs() > sy.abs() * 1.25_f32)
                                    || f.moved > MENU_STILL
                                {
                                    *pressed = Some(MouseButton::Left);
                                    // Anchor the press at `f.start` so sliders and draggable
                                    // controls begin dragging from the exact touched target.
                                    self.pointer_move(event_loop, id, f.device, f.start, &batch);
                                    self.pointer_button(
                                        event_loop,
                                        id,
                                        f.device,
                                        MouseButton::Left,
                                        true,
                                    );
                                }
                            } else if f.moved > STILL {
                                *pressed = Some(MouseButton::Left);
                                // Anchor the press at `f.start` so container slots and station lists
                                // begin dragging from the exact touched target before moving to `at`.
                                self.pointer_move(event_loop, id, f.device, f.start, &batch);
                                self.pointer_button(
                                    event_loop,
                                    id,
                                    f.device,
                                    MouseButton::Left,
                                    true,
                                );
                            }
                        }
                        if self.screen == Screen::Playing
                            && self.title.is_some()
                            && self.title_skin_drag(f.start, dx, &batch)
                        {
                            // The title's (or the wardrobe's) player turns under the finger.
                            *scrolling = true;
                        } else if self.screen == Screen::Playing
                            && self.wardrobe.open
                            && self.title.is_some()
                        {
                            // The wardrobe's grid follows the finger.
                            *scrolling = *scrolling || f.moved > MENU_STILL;
                            if *scrolling {
                                self.wardrobe_drag(dy, &batch);
                            }
                        } else if *scrolling && grid {
                            let names = &self.pack.names;
                            self.creative_screen.drag_rows(-dy / 18.0_f32, names);
                            self.creative_screen.view = self.creative_screen.target_row(names);
                        } else if *scrolling {
                            // `game.rs` divides `PixelDelta.y` by `30.0`; passing GUI `dy` directly
                            // lets mobile lists multiply `d * 30.0_f32` for exact 1:1 GUI-px scrolling.
                            let delta = MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                                0.0_f64,
                                f64::from(dy) * 1.0_f64,
                            ));
                            self.window_event(
                                event_loop,
                                id,
                                WindowEvent::MouseWheel {
                                    device_id: f.device,
                                    delta,
                                    phase: TouchPhase::Moved,
                                },
                            );
                        } else {
                            self.pointer_move(event_loop, id, f.device, at, &batch);
                        }
                        if !was_scrolling && *scrolling {
                            ore_ui::set_pointer_down(false, at.0, at.1);
                        }
                    }
                    Role::DPad { dir } => {
                        let layout = self.touch_layout(&batch);
                        if let Some(dpad) = layout.dpad {
                            let allow_diags =
                                dir.is_some() || dpad.up.contains(at, 2.0) || f.moved > STILL;
                            *dir = dpad.hit_dir(at, allow_diags);
                        }
                    }
                    Role::Look { .. } | Role::Key(Key::Attack | Key::Use)
                        if self.screen == Screen::Playing && self.title.is_none() =>
                    {
                        // Two fingers on the view pinch when enabled (touch_camera.rs); one turns it.
                        let other = self
                            .touch
                            .fingers
                            .iter()
                            .find(|o| o.id != f.id && matches!(o.role, Role::Look { .. }))
                            .map(|o| o.at);
                        if self.settings.touch_pinch_camera
                            && let (Some(other), Role::Look { .. }) = (other, f.role)
                        {
                            f.moved = f.moved.max(STILL * 4.0);
                            let span = distance(at, other).max(1.0);
                            if let Some(before) = self.touch.pinch {
                                self.touch_pinch(before / span);
                            }
                            self.touch.pinch = Some(span);
                        } else if other.is_none()
                            || self
                                .touch
                                .fingers
                                .iter()
                                .find(|o| matches!(o.role, Role::Look { .. }))
                                .is_some_and(|o| o.id == f.id)
                        {
                            self.touch_turn(dx, dy, LOOK);
                        }
                        if matches!(f.role, Role::Look { .. }) && self.touch_is_tap_mode() {
                            self.touch.aim = Some((at, Instant::now() + AIM_AFTER));
                        }
                    }
                    _ => {}
                }
                self.touch.fingers[i] = f;
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                let Some(i) = self.touch.fingers.iter().position(|f| f.id == t.id) else {
                    return;
                };
                let f = self.touch.fingers.remove(i);
                self.touch.pinch = None;
                let cancelled = t.phase == TouchPhase::Cancelled;
                if matches!(f.role, Role::Pointer { .. }) {
                    let other_pointer = self.touch.fingers.iter().find(|o| {
                        matches!(
                            o.role,
                            Role::Pointer {
                                scrolling: false,
                                ..
                            }
                        )
                    });
                    if let Some(other) = other_pointer {
                        ore_ui::set_pointer_down(true, other.at.0, other.at.1);
                    } else {
                        ore_ui::set_pointer_down(false, at.0, at.1);
                    }
                }
                match f.role {
                    // The title's player, account button and sign-in panel.
                    Role::Pointer {
                        pressed: None,
                        scrolling: false,
                    } if !cancelled
                        && self.screen == Screen::Playing
                        && self.title_skin_tap(at, &batch) => {}
                    Role::Pointer { pressed, scrolling } => {
                        if scrolling && self.screen == Screen::Creative {
                            self.creative_screen.snap(&self.pack.names);
                        }
                        let page = self.touch_page();
                        let tap_pos = if !scrolling && pressed.is_none() && f.moved <= MENU_STILL {
                            f.start
                        } else {
                            at
                        };
                        self.pointer_move(event_loop, id, f.device, tap_pos, &batch);
                        if let Some(button) = pressed {
                            self.pointer_button(event_loop, id, f.device, button, false);
                        } else if !scrolling && !cancelled {
                            let left = MouseButton::Left;
                            self.pointer_button(event_loop, id, f.device, left, true);
                            self.pointer_button(event_loop, id, f.device, left, false);
                        }
                        // A tap that opened another screen (Singleplayer, whose world list
                        // focuses its search) is not a tap on a field.
                        self.touch.tapped = !scrolling && !cancelled && self.touch_page() == page;
                    }
                    Role::Look { hold } => {
                        if self.touch_is_tap_mode() {
                            self.touch.aim = Some((f.at, Instant::now() + AIM_AFTER));
                        }
                        if hold == Hold::None
                            && !cancelled
                            && f.down.elapsed() < TAP
                            && f.moved < STILL
                        {
                            if self.touch_is_tap_mode() && self.touch_on_mob() {
                                self.touch.attack_pulse = true;
                            } else {
                                self.touch.use_pulse = true;
                            }
                        }
                    }
                    Role::Key(Key::FlyDown) => {
                        if !self
                            .touch
                            .fingers
                            .iter()
                            .any(|o| o.role == Role::Key(Key::FlyDown))
                        {
                            self.touch.fly_down_held = false;
                            self.keys.remove(&KeyCode::ShiftLeft);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// What a finger put down in the world drives.
    fn world_role(&self, at: (f32, f32), batch: &HudBatch) -> Role {
        let layout = self.touch_layout(batch);
        let slop = 2.5;
        // Buttons take priority over hotbar/movement zones.
        for btn in &layout.buttons {
            if btn.rect.contains(at, slop) {
                return Role::Key(btn.key);
            }
        }
        // Hotbar slots.
        if layout.hotbar.contains(at, 2.0) {
            let slot = ((at.0 - layout.hotbar.x) / 20.0).floor().clamp(0.0, 8.0) as usize;
            return Role::Hotbar {
                slot,
                dropped: false,
            };
        }
        // Classic D-Pad directional pads (center tile was already matched above as Sneak/Jump).
        if let Some(dpad) = &layout.dpad {
            if let Some(dir) = dpad.hit_dir(at, true) {
                return Role::DPad { dir: Some(dir) };
            }
            if dpad.bounds().contains(at, 2.0) {
                return Role::DPad { dir: None };
            }
        }
        // Virtual Joystick: only capture taps inside the visible joystick area (+10 GUI px
        // margin) so taps anywhere else on the left side go straight to Role::Look.
        if let Some(stick) = &layout.stick
            && (at.0 - stick.rest.0).abs() <= stick.base_half + 10.0_f32
            && (at.1 - stick.rest.1).abs() <= stick.base_half + 10.0_f32
        {
            let min_x = layout.insets.left + stick.base_half + 4.0_f32;
            let max_x = (batch.width - layout.insets.right - stick.base_half - 4.0_f32).max(min_x);
            let min_y = layout.insets.top + stick.base_half + 4.0_f32;
            let max_y = (batch.height - layout.insets.bottom - stick.base_half - 4.0_f32).max(min_y);
            let anchor = (at.0.clamp(min_x, max_x), at.1.clamp(min_y, max_y));
            return Role::Stick { anchor };
        }
        Role::Look { hold: Hold::None }
    }

    /// Intercept all touch events while the Bedrock "Customize Controls" layout editor is active.
    fn touch_editor_event(&mut self, t: Contact, at: (f32, f32), batch: &HudBatch) {
        let layout = self.touch_layout(batch);
        let toolbar = EditorToolbar::layout(batch.width, batch.height, layout.insets);
        match t.phase {
            TouchPhase::Started => {
                if let Some(action) = toolbar.hit(at) {
                    self.touch.editor.toolbar_press = Some((t.id, action));
                    ore_ui::set_pointer_down(true, at.0, at.1);
                    return;
                }
                if toolbar.panel.contains(at, 2.0_f32) {
                    return;
                }
                if let Some(id) = editor_hit_control(&layout, at) {
                    self.touch.editor.selected = Some(id);
                    self.touch.editor.drag_finger = Some(t.id);
                    self.touch.editor.drag_start = at;
                    self.touch.editor.drag_origin_offset = self.settings.touch_offset(id);
                    self.touch_haptic(10);
                }
            }
            TouchPhase::Moved => {
                if self
                    .touch
                    .editor
                    .toolbar_press
                    .is_some_and(|(fid, _)| fid == t.id)
                {
                    ore_ui::update_pointer_pos(at.0, at.1);
                    return;
                }
                if self.touch.editor.drag_finger == Some(t.id)
                    && let Some(id) = self.touch.editor.selected
                {
                    let max_dx = batch.width.max(64.0_f32);
                    let max_dy = batch.height.max(64.0_f32);
                    let dx = (self.touch.editor.drag_origin_offset.0
                        + (at.0 - self.touch.editor.drag_start.0))
                        .round()
                        .clamp(-max_dx, max_dx);
                    let dy = (self.touch.editor.drag_origin_offset.1
                        + (at.1 - self.touch.editor.drag_start.1))
                        .round()
                        .clamp(-max_dy, max_dy);
                    self.settings.set_touch_offset(id, dx, dy);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.touch.editor.drag_finger == Some(t.id) {
                    self.touch.editor.drag_finger = None;
                }
                if let Some((fid, action)) = self.touch.editor.toolbar_press
                    && fid == t.id
                {
                    self.touch.editor.toolbar_press = None;
                    ore_ui::set_pointer_down(false, at.0, at.1);
                    if t.phase == TouchPhase::Ended && toolbar.hit(at) == Some(action) {
                        self.run_editor_action(action);
                    }
                }
            }
        }
    }

    fn run_editor_action(&mut self, action: EditorAction) {
        match action {
            EditorAction::SizeDown => {
                if let Some(id) = self.touch.editor.selected {
                    let cur = self.settings.touch_scale_for(id);
                    let next = ((cur - 0.1_f32) * 10.0_f32).round() / 10.0_f32;
                    self.settings.set_touch_scale(id, next);
                    self.touch_haptic(12);
                    self.audio.play_button_click();
                }
            }
            EditorAction::SizeUp => {
                if let Some(id) = self.touch.editor.selected {
                    let cur = self.settings.touch_scale_for(id);
                    let next = ((cur + 0.1_f32) * 10.0_f32).round() / 10.0_f32;
                    self.settings.set_touch_scale(id, next);
                    self.touch_haptic(12);
                    self.audio.play_button_click();
                }
            }
            EditorAction::ResetSelected => {
                if let Some(id) = self.touch.editor.selected {
                    self.settings.set_touch_offset(id, 0.0_f32, 0.0_f32);
                    self.settings.set_touch_scale(id, 1.0_f32);
                    self.touch_haptic(14);
                    self.audio.play_button_click();
                }
            }
            EditorAction::ResetAll => {
                self.settings.reset_touch_layout();
                self.touch_haptic(18);
                self.audio.play_button_click();
            }
            EditorAction::SaveDone => {
                self.settings.save(&Self::options_path());
                self.touch.editor.close();
                self.touch_haptic(16);
                self.audio.play_button_click();
            }
        }
    }

    /// A key's default mapping pressed and released (chat, inventory, view), as the keyboard
    /// does: through the pad, the menus would take the controller's cursor and keyboard.
    fn touch_key(&mut self, key: KeyCode) {
        let pressed = self
            .mapped_key(key, true, false)
            .and_then(|()| self.mapped_key(key, false, false));
        if let Err(e) = pressed {
            log::warn!("Horizon: touch {key:?}: {e}");
        }
    }

    /// The screen a tap was on: a tap that changes it did not aim at a field.
    fn touch_page(
        &self,
    ) -> (
        Screen,
        Option<std::mem::Discriminant<horizon_client::title::Mode>>,
        bool,
        bool,
    ) {
        (
            self.screen,
            self.title.as_ref().map(|t| std::mem::discriminant(&t.mode)),
            self.sign_edit.is_some(),
            self.book.is_some(),
        )
    }

    /// Sneak and sprint flip at each press of their button, whether the game holds or
    /// toggles their keys.
    fn touch_toggle(&mut self, key: KeyCode) {
        let toggles = match key {
            KeyCode::ShiftLeft => self.settings.toggle_crouch,
            _ => self.settings.toggle_sprint,
        };
        let result = if toggles {
            self.mapped_key(key, true, false)
                .and_then(|()| self.mapped_key(key, false, false))
        } else {
            let held = self.keys.contains(&key);
            self.mapped_key(key, !held, false)
        };
        if let Err(e) = result {
            log::warn!("Horizon: touch {key:?}: {e}");
        }
    }

    fn pointer_move(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        device_id: DeviceId,
        at: (f32, f32),
        batch: &HudBatch,
    ) {
        let position = PhysicalPosition::new(
            f64::from(at.0 * batch.scale),
            f64::from(at.1 * batch.scale),
        );
        self.window_event(
            event_loop,
            id,
            WindowEvent::CursorMoved {
                device_id,
                position,
            },
        );
    }

    fn pointer_button(
        &mut self,
        event_loop: &ActiveEventLoop,
        id: WindowId,
        device_id: DeviceId,
        button: MouseButton,
        pressed: bool,
    ) {
        let state = if pressed {
            ElementState::Pressed
        } else {
            ElementState::Released
        };
        self.window_event(
            event_loop,
            id,
            WindowEvent::MouseInput {
                device_id,
                state,
                button,
            },
        );
    }

    /// Android's back key: exits the layout editor if open, else the pad's Start.
    pub(super) fn touch_back(&mut self) {
        if self.touch.editor.active {
            self.settings.save(&Self::options_path());
            self.touch.editor.close();
            return;
        }
        self.touch.pulses.push(Button::Start);
    }

    /// Before the pads are read: the virtual pad the fingers hold, hotbar hold-drop,
    /// dismount pulse, fly-down hold, jump tap pulse, and an inventory's right button.
    pub(super) fn touch_frame(&mut self, event_loop: &ActiveEventLoop) {
        self.touch.mode = if self.touch_is_tap_mode() {
            Mode::Tap
        } else {
            Mode::Aim
        };

        // Poll one-shot quick-navigation request to Add-ons (Mods / Shaders / Resource Packs).
        if let Some(tab) = ore_ui::take_addons_page_request() {
            let page = match tab {
                1 => horizon_client::options_ui::Page::ShaderPacks,
                2 => horizon_client::options_ui::Page::Packs,
                _ => horizon_client::options_ui::Page::Mods,
            };
            self.open_options_at(self.title.is_some(), page);
        }

        // Poll one-shot "Customize Controls..." request from Options -> Touch.
        if ore_ui::take_touch_editor_request()
            && self.player.is_some()
            && self.title.is_none()
        {
            let _ = self.ui.options.release();
            self.options_to_world_options = false;
            self.dragging = false;
            self.keys.clear();
            self.touch.fingers.clear();
            self.touch.pulses.clear();
            self.touch.use_pulse = false;
            self.touch.attack_pulse = false;
            self.touch.jump_until = None;
            self.touch.pinch = None;
            ore_ui::set_pointer_down(false, 0.0_f32, 0.0_f32);
            self.screen = Screen::Playing;
            self.touch.active = true;
            ore_ui::set_touch_active(true);
            self.touch.editor = TouchEditor {
                active: true,
                selected: Some(if self.touch_scheme() == Scheme::ClassicDpad {
                    "dpad"
                } else {
                    "stick"
                }),
                drag_finger: None,
                drag_start: (0.0_f32, 0.0_f32),
                drag_origin_offset: (0.0_f32, 0.0_f32),
                toolbar_press: None,
            };
        }

        if !self.touch_active() {
            return;
        }

        if self.touch.editor.active {
            if self.player.is_none() || self.title.is_some() || self.screen != Screen::Playing {
                self.touch.editor.close();
            } else {
                self.touch.jump_until = None;
                self.touch.pulses.clear();
                self.touch.use_pulse = false;
                self.touch.attack_pulse = false;
                if self.touch.fly_down_held {
                    self.touch.fly_down_held = false;
                    self.keys.remove(&KeyCode::ShiftLeft);
                }
                if self.touch.dismount_until.take().is_some() {
                    self.keys.remove(&KeyCode::ShiftLeft);
                }
                if self.touch.player_list {
                    self.touch.player_list = false;
                    self.keys.remove(&KeyCode::Tab);
                }
                if self.touch.injected_pad {
                    self.pad.injected = PadState::default();
                    self.touch.injected_pad = false;
                }
                return;
            }
        }

        let in_menu = self.touch_in_menu();

        // Release transient held keys cleanly when leaving world play.
        if in_menu || self.player.is_none() {
            self.touch.jump_until = None;
            if self.touch.fly_down_held {
                self.touch.fly_down_held = false;
                self.keys.remove(&KeyCode::ShiftLeft);
            }
            if self.touch.dismount_until.take().is_some() {
                self.keys.remove(&KeyCode::ShiftLeft);
            }
            if self.touch.player_list {
                self.touch.player_list = false;
                self.keys.remove(&KeyCode::Tab);
            }
        } else {
            // Dismount pulse expiry.
            if let Some(until) = self.touch.dismount_until {
                if self.riding.is_none() || Instant::now() >= until {
                    self.touch.dismount_until = None;
                    if !self.touch.fly_down_held {
                        self.keys.remove(&KeyCode::ShiftLeft);
                    }
                } else {
                    self.keys.insert(KeyCode::ShiftLeft);
                }
            }
            // Release Fly Down automatically if the player landed / stopped flying.
            if self.touch.fly_down_held {
                let still_flying = self.player.as_ref().is_some_and(|p| p.flying);
                let finger_down = self
                    .touch
                    .fingers
                    .iter()
                    .any(|f| f.role == Role::Key(Key::FlyDown));
                if !still_flying || !finger_down {
                    self.touch.fly_down_held = false;
                    self.keys.remove(&KeyCode::ShiftLeft);
                } else {
                    self.keys.insert(KeyCode::ShiftLeft);
                }
            }
        }

        // Inventory / container / creative long-press right-click (half-stack / single item).
        if let Some(window) = self.window.as_ref().map(|w| w.id())
            && self.touch_in_container()
        {
            for i in 0..self.touch.fingers.len() {
                let f = self.touch.fingers[i];
                if let Role::Pointer {
                    pressed: None,
                    scrolling: false,
                } = f.role
                    && f.down.elapsed() >= TAP
                    && f.moved < STILL
                {
                    self.touch.fingers[i].role = Role::Pointer {
                        pressed: Some(MouseButton::Right),
                        scrolling: false,
                    };
                    self.pointer_button(event_loop, window, f.device, MouseButton::Right, true);
                }
            }
        }

        let mut state = PadState::default();
        let tap_mode = self.touch_is_tap_mode();
        let stick_reach = self
            .gui_scale()
            .and_then(|b| self.touch_layout(&b).stick.map(|s| s.reach))
            .unwrap_or(24.0);
        let spectator = self.spectator();

        for i in 0..self.touch.fingers.len() {
            let f = self.touch.fingers[i];
            match f.role {
                Role::Stick { anchor } if !in_menu => {
                    let (dx, dy) = (f.at.0 - anchor.0, f.at.1 - anchor.1);
                    let length = (dx * dx + dy * dy).sqrt().max(stick_reach);
                    state.left = [dx / length, -dy / length];
                }
                Role::DPad { dir: Some(dir) } if !in_menu => {
                    state.left = dir.vector();
                }
                Role::Look { mut hold } if !in_menu => {
                    if tap_mode {
                        self.touch.aim = Some((f.at, Instant::now() + AIM_AFTER));
                    }
                    if hold == Hold::None && f.down.elapsed() >= TAP && f.moved < STILL {
                        hold = if tap_mode && self.touch_on_mob() {
                            self.touch.use_pulse = true;
                            Hold::Used
                        } else if self.held_uses_over_time() {
                            Hold::Use
                        } else {
                            Hold::Attack
                        };
                        self.touch.fingers[i].role = Role::Look { hold };
                    }
                    match hold {
                        Hold::Attack => state.triggers[1] = 1.0,
                        Hold::Use => state.triggers[0] = 1.0,
                        Hold::None | Hold::Used => {}
                    }
                }
                Role::Key(Key::Attack) if !in_menu => state.triggers[1] = 1.0,
                Role::Key(Key::Use) if !in_menu => state.triggers[0] = 1.0,
                Role::Key(Key::Jump | Key::FlyUp) if !in_menu => state.set(Button::South, true),
                Role::Hotbar { slot, dropped } if !in_menu && !dropped && !spectator => {
                    if f.moved < STILL * 1.5
                        && self.inventory.get(slot).and_then(Option::as_ref).is_some()
                        && f.down.elapsed() >= DROP_START + DROP_HOLD
                    {
                        self.selected = slot;
                        if self.remote.is_some() {
                            self.touch_key(KeyCode::KeyQ);
                        } else {
                            self.drop_held(true);
                        }
                        self.touch_haptic(22);
                        self.touch.fingers[i].role = Role::Hotbar {
                            slot,
                            dropped: true,
                        };
                    }
                }
                _ => {}
            }
        }

        // Sustain brief jump pulse across the 20 Hz tick boundary so quick taps jump reliably.
        if !in_menu
            && let Some(until) = self.touch.jump_until
        {
            if Instant::now() < until {
                state.set(Button::South, true);
            } else {
                self.touch.jump_until = None;
            }
        }

        // Free third person: the player walks where the stick points from the camera, and
        // faces the aim to hit or use.
        if !in_menu {
            state.left = self.orbit_walk(state.left);
            if state.triggers[0] > 0.0
                || state.triggers[1] > 0.0
                || self.touch.use_pulse
                || self.touch.attack_pulse
            {
                let aim = self.touch_aim();
                self.orbit_face(aim);
            }
        }
        for button in std::mem::take(&mut self.touch.pulses) {
            state.set(button, true);
        }
        if std::mem::take(&mut self.touch.use_pulse) {
            state.triggers[0] = 1.0;
        }
        if std::mem::take(&mut self.touch.attack_pulse) {
            state.triggers[1] = 1.0;
        }
        let active_pad = state != PadState::default();
        if active_pad || self.touch.injected_pad {
            self.pad.injected = state;
            self.touch.injected_pad = active_pad;
        }
    }

    /// Tap mode's aim: the yaw and pitch of the ray through the finger, while one is down or
    /// just lifted.
    fn touch_aim(&self) -> Option<(f32, f32)> {
        let (w, h) = self.touch.gui;
        let at = if self.touch_is_tap_mode() {
            let (at, until) = self.touch.aim?;
            let held = self
                .touch
                .fingers
                .iter()
                .any(|f| matches!(f.role, Role::Look { .. }));
            if !held && Instant::now() > until {
                return None;
            }
            at
        } else if self.touch_active() && !self.camera_type.first_person() {
            // Third person aims through the screen's centre (the crosshair, shift lock's reticle).
            (w / 2.0, h / 2.0)
        } else {
            return None;
        };
        // The camera the frame was drawn from: the eye, or behind or before the player in
        // the third-person views.
        let (camera, view_yaw, view_pitch, fov) = self.locator_camera?;
        if w <= 0.0 || h <= 0.0 || fov <= 0.0 {
            return None;
        }
        let ndc = (
            f64::from(2.0 * at.0 / w - 1.0),
            f64::from(1.0 - 2.0 * at.1 / h),
        );
        let tan_v = (f64::from(fov) / 2.0).to_radians().tan();
        let tan_h = tan_v * f64::from(w / h);
        let f = glam::DVec3::from_array(super::view_vector(view_yaw, view_pitch));
        let up = glam::DVec3::from_array(super::view_vector(view_yaw, view_pitch - 90.0));
        let right = f.cross(up);
        let mut dir = (f + right * (ndc.0 * tan_h) + up * (ndc.1 * tan_v)).normalize();
        // Away from the eye, aim from it at what the finger is on (or at the far end of the
        // reach): picking casts from the eye.
        let eye = glam::DVec3::from_array(self.eye_position()?);
        let camera = glam::DVec3::from_array(camera);
        let away = camera.distance(eye);
        if away > 0.01 {
            let reach = self.reach() + away;
            let point = self
                .clip_ray(camera.to_array(), dir.to_array(), reach)
                .map_or(camera + dir * reach, |hit| {
                    glam::DVec3::from_array(hit.point)
                });
            dir = (point - eye).normalize_or(dir);
        }
        let pitch = (-dir.y).asin().to_degrees();
        let yaw = (-dir.x).atan2(dir.z).to_degrees();
        Some((yaw as f32, pitch as f32))
    }

    /// Tap mode: a mob or a player is under the finger, before any block.
    fn touch_on_mob(&mut self) -> bool {
        self.with_touch_aim(|g| {
            let before = |hit: Option<f64>| hit.is_some_and(|d| g.before_block(d));
            before(g.mob_hit().map(|h| h.1)) || before(g.guest_hit().map(|h| h.1))
        })
    }

    /// Third person with the touch controls in aim mode shows the crosshair (shift lock its
    /// reticle instead).
    pub(super) fn touch_third_person_crosshair(&self) -> bool {
        self.touch_active() && !self.touch_is_tap_mode() && !self.shift_locked()
    }

    /// Runs `f` with the view turned to tap mode's aim, if there is one.
    pub(super) fn with_touch_aim<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some((yaw, pitch)) = self.touch_aim() else {
            return f(self);
        };
        let saved = (self.yaw, self.pitch);
        self.yaw = yaw;
        self.pitch = pitch;
        let result = f(self);
        // Turns made meanwhile still count.
        self.yaw = saved.0 + (self.yaw - yaw);
        self.pitch = saved.1 + (self.pitch - pitch);
        result
    }

    /// The block the outline goes round: tap mode's aim, none in tap mode with no finger
    /// down, else the crosshair's.
    pub(super) fn touch_pick(&mut self) -> Option<super::Hit> {
        if self.touch_active() && self.touch_is_tap_mode() && self.touch_aim().is_none() {
            return None;
        }
        self.with_touch_aim(|g| g.pick())
    }

    pub(super) fn draw_touch(&mut self, batch: &mut HudBatch) {
        self.touch.gui = (batch.width, batch.height);
        let editor = self.touch.editor.active;
        if !self.touch_active()
            || self.touch_in_menu()
            || self.player.is_none()
            || (!editor && self.ui.hide_gui)
        {
            return;
        }
        let layout = self.touch_layout(batch);
        let atlas = &self.gui.atlas;
        let base_opacity = if self.settings.touch_opacity.is_finite() {
            self.settings.touch_opacity.clamp(0.2_f32, 1.0_f32)
        } else {
            0.75_f32
        };
        let opacity = if editor {
            base_opacity.max(0.85_f32)
        } else {
            base_opacity
        };

        if editor {
            draw_editor_backdrop(batch, atlas, layout.insets);
        }

        // 1. Draw Movement Control: Virtual Thumbstick (Schemes 0 & 1) or Classic D-Pad (Scheme 2).
        if let Some(stick) = &layout.stick {
            let active_finger = if editor {
                None
            } else {
                self.touch.fingers.iter().find_map(|f| match f.role {
                    Role::Stick { anchor } => Some((anchor, f.at)),
                    _ => None,
                })
            };
            let (base, knob, active) = match active_finger {
                Some((anchor, at)) => {
                    let (dx, dy) = (at.0 - anchor.0, at.1 - anchor.1);
                    let len = (dx * dx + dy * dy).sqrt().max(stick.reach);
                    (
                        anchor,
                        (
                            anchor.0 + dx / len * stick.reach,
                            anchor.1 + dy / len * stick.reach,
                        ),
                        true,
                    )
                }
                None => (stick.rest, stick.rest, false),
            };
            draw_virtual_joystick(
                batch,
                atlas,
                base,
                knob,
                stick.base_half,
                stick.knob_half,
                opacity,
                active,
            );
        }

        if let Some(dpad) = &layout.dpad {
            let active_dir = if editor {
                None
            } else {
                self.touch.fingers.iter().find_map(|f| match f.role {
                    Role::DPad { dir } => dir,
                    _ => None,
                })
            };
            draw_classic_dpad(batch, atlas, dpad, active_dir, opacity);
        }

        // 2. Draw all Action, Utility, Top-Bar, Inventory & Context Interact buttons.
        let sneaking = !editor && self.keys.contains(&KeyCode::ShiftLeft) && !self.touch.fly_down_held;
        let sprinting = !editor
            && (self.keys.contains(&KeyCode::ControlLeft)
                || self.player.as_ref().is_some_and(|p| p.sprinting));
        let shift_locked = !editor && self.shift_locked();
        let players_open = !editor
            && match self.settings.touch_top_button {
                0 => self.touch.player_list,
                1 => self.debug,
                3 => self.ui.hide_gui,
                _ => false,
            };

        for btn in &layout.buttons {
            let pressed = !editor
                && self
                    .touch
                    .fingers
                    .iter()
                    .any(|f| f.role == Role::Key(btn.key));
            let toggled = match btn.key {
                Key::Sneak => sneaking,
                Key::Sprint => sprinting,
                Key::Lock => shift_locked,
                Key::Players => players_open,
                _ => false,
            };

            if btn.key == Key::ContextInteract {
                if let Some(label) = layout.context_label {
                    draw_context_pill(batch, atlas, btn.rect, label, opacity, pressed);
                }
                continue;
            }

            let y_off = draw_touch_button_chrome(
                batch,
                atlas,
                btn.rect,
                opacity,
                pressed,
                toggled,
                btn.primary,
            );
            draw_key_icon(
                batch,
                atlas,
                btn.key,
                self.settings.touch_top_button,
                btn.rect,
                y_off,
                opacity,
                pressed || toggled,
            );
        }

        if editor {
            draw_editor_overlay(batch, atlas, &layout, &self.touch.editor, &self.settings);
            return;
        }

        // 3. Hotbar Hold-to-Drop crisp Ore UI fill progress bar above the held slot.
        if !self.spectator() {
            for f in &self.touch.fingers {
                if let Role::Hotbar {
                    slot,
                    dropped: false,
                } = f.role
                    && f.moved < STILL * 1.5_f32
                    && self.inventory.get(slot).and_then(Option::as_ref).is_some()
                    && let Some(over) = f.down.elapsed().checked_sub(DROP_START)
                {
                    let progress = (over.as_secs_f32() / DROP_HOLD.as_secs_f32()).clamp(0.0_f32, 1.0_f32);
                    let bar_x = layout.hotbar.x + 1.0_f32 + slot as f32 * 20.0_f32 + 1.0_f32;
                    let bar_y = (layout.hotbar.y - 7.0_f32).max(layout.insets.top + 2.0_f32);
                    ore_ui::split_stack_bar(batch, atlas, bar_x, bar_y, 18.0_f32, 5.0_f32, progress);
                }
            }
        }

        // 4. Shift-lock crisp pixel reticle at the centre of the viewport.
        if shift_locked {
            draw_pixel_reticle(
                batch,
                atlas,
                (batch.width * 0.5_f32).floor(),
                (batch.height * 0.5_f32).floor(),
                5.0_f32,
                ore_ui::scale_alpha(ore_ui::TEXT_PRIMARY, (opacity + 0.2_f32).min(1.0_f32)),
                ore_ui::scale_alpha(ore_ui::BORDER_OUTER, (opacity + 0.15_f32).min(1.0_f32)),
            );
        }

        // 5. Tap mode crisp pixel target frame + Ore UI mining progress bar around the finger.
        if layout.scheme != Scheme::JoystickAim {
            let progress = self
                .mining
                .as_ref()
                .map_or(0.0_f32, |m| m.progress.clamp(0.0_f32, 1.0_f32));
            for f in &self.touch.fingers {
                if let Role::Look { hold } = f.role {
                    let cx = f.at.0.floor();
                    let cy = f.at.1.floor();
                    let frame_half = 11.0_f32;
                    draw_pixel_reticle(
                        batch,
                        atlas,
                        cx,
                        cy,
                        frame_half,
                        ore_ui::scale_alpha(
                            if hold == Hold::Attack {
                                ore_ui::accent_bright()
                            } else {
                                ore_ui::TEXT_PRIMARY
                            },
                            (opacity + 0.15_f32).min(1.0_f32),
                        ),
                        ore_ui::scale_alpha(ore_ui::BORDER_OUTER, (opacity + 0.1_f32).min(1.0_f32)),
                    );
                    if hold == Hold::Attack && progress > 0.0_f32 {
                        let bar_w = 28.0_f32;
                        let bar_x = (cx - bar_w * 0.5_f32).clamp(
                            layout.insets.left + 2.0_f32,
                            batch.width - layout.insets.right - bar_w - 2.0_f32,
                        );
                        let bar_y = (cy - frame_half - 9.0_f32).max(layout.insets.top + 2.0_f32);
                        ore_ui::split_stack_bar(batch, atlas, bar_x, bar_y, bar_w, 5.0_f32, progress);
                    }
                }
            }
        }
    }
}

/// Hit-test which editable control ID (if any) lies under `at` in the layout editor.
fn editor_hit_control(layout: &TouchLayout, at: (f32, f32)) -> Option<&'static str> {
    if layout.top_bar.contains(at, 3.0_f32) {
        return Some("top_bar");
    }
    for btn in layout.buttons.iter().rev() {
        if btn.control_id != "top_bar"
            && btn.control_id != "dpad"
            && btn.rect.contains(at, 4.0_f32)
        {
            return Some(btn.control_id);
        }
    }
    if let Some(stick) = &layout.stick
        && stick.bounds().contains(at, 4.0_f32)
    {
        return Some("stick");
    }
    if let Some(dpad) = &layout.dpad
        && dpad.bounds().contains(at, 4.0_f32)
    {
        return Some("dpad");
    }
    None
}

/// Subtle dimmed scrim + crisp 16px alignment grid for the touch layout editor.
fn draw_editor_backdrop(batch: &mut HudBatch, atlas: &HudAtlas, insets: SafeInsets) {
    ore_ui::fill_argb(
        batch,
        atlas,
        0.0_f32,
        0.0_f32,
        batch.width,
        batch.height,
        0x5814_1417,
    );
    let left = insets.left.floor();
    let right = (batch.width - insets.right).max(left).floor();
    let top = insets.top.floor();
    let bottom = (batch.height - insets.bottom).max(top).floor();
    let grid_color = 0x20FF_FFFF;
    let step = 16.0_f32;
    let mut x = left + step;
    while x < right {
        ore_ui::fill_argb(batch, atlas, x, top, 1.0_f32, bottom - top, grid_color);
        x += step;
    }
    let mut y = top + step;
    while y < bottom {
        ore_ui::fill_argb(batch, atlas, left, y, right - left, 1.0_f32, grid_color);
        y += step;
    }
    // Center symmetry guides.
    let cx = ((left + right) * 0.5_f32).floor();
    let cy = ((top + bottom) * 0.5_f32).floor();
    ore_ui::fill_argb(batch, atlas, cx, top, 1.0_f32, bottom - top, 0x38FF_FFFF);
    ore_ui::fill_argb(batch, atlas, left, cy, right - left, 1.0_f32, 0x38FF_FFFF);
}

/// Draw selection frames around editable controls and the compact Ore UI editor toolbar.
fn draw_editor_overlay(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    layout: &TouchLayout,
    editor: &TouchEditor,
    settings: &horizon_client::settings::Settings,
) {
    let selected = editor.selected;
    let accent = ore_ui::accent_bright();
    let idle_outline = 0x55FF_FFFF;

    let draw_frame = |batch: &mut HudBatch, rect: Rect, id: &str| {
        if selected == Some(id) {
            let fx = (rect.x - 2.0_f32).max(0.0_f32);
            let fy = (rect.y - 2.0_f32).max(0.0_f32);
            let fw = rect.w + 4.0_f32;
            let fh = rect.h + 4.0_f32;
            ore_ui::border_2px(batch, atlas, fx, fy, fw, fh, accent);
            // Crisp 3x3 corner handles.
            let hsz = 3.0_f32;
            ore_ui::fill_argb(batch, atlas, fx, fy, hsz, hsz, ore_ui::TEXT_PRIMARY);
            ore_ui::fill_argb(batch, atlas, fx + fw - hsz, fy, hsz, hsz, ore_ui::TEXT_PRIMARY);
            ore_ui::fill_argb(batch, atlas, fx, fy + fh - hsz, hsz, hsz, ore_ui::TEXT_PRIMARY);
            ore_ui::fill_argb(
                batch,
                atlas,
                fx + fw - hsz,
                fy + fh - hsz,
                hsz,
                hsz,
                ore_ui::TEXT_PRIMARY,
            );
        } else {
            ore_ui::border_1px(
                batch,
                atlas,
                rect.x - 1.0_f32,
                rect.y - 1.0_f32,
                rect.w + 2.0_f32,
                rect.h + 2.0_f32,
                idle_outline,
            );
        }
    };

    draw_frame(batch, layout.top_bar, "top_bar");
    if let Some(stick) = &layout.stick {
        draw_frame(batch, stick.bounds(), "stick");
    }
    if let Some(dpad) = &layout.dpad {
        draw_frame(batch, dpad.bounds(), "dpad");
    }
    for btn in &layout.buttons {
        if btn.control_id != "top_bar" && btn.control_id != "dpad" {
            draw_frame(batch, btn.rect, btn.control_id);
        }
    }

    // Compact Ore UI Editor Toolbar safely inside SafeInsets.
    let toolbar = EditorToolbar::layout(batch.width, batch.height, layout.insets);
    ore_ui::panel(
        batch,
        atlas,
        toolbar.panel.x,
        toolbar.panel.y,
        toolbar.panel.w,
        toolbar.panel.h,
        true,
    );
    let title_fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
    let accent_fg = ore_ui::argb_to_abgr(accent);
    let header_y = toolbar.panel.y + 6.0_f32;
    batch.text(
        atlas,
        "Customize Controls",
        toolbar.panel.x + 6.0_f32,
        header_y,
        title_fg,
        true,
    );
    let status = if let Some(id) = selected {
        let pct = (settings.touch_scale_for(id) * 100.0_f32).round() as i32;
        format!("{} ({pct}%)", control_display_name(id))
    } else {
        "Tap a control to edit".to_owned()
    };
    let status_w = HudBatch::text_width(atlas, &status);
    let status_x = (toolbar.panel.x + toolbar.panel.w - 6.0_f32 - status_w)
        .max(toolbar.panel.x + 108.0_f32);
    batch.text(atlas, &status, status_x, header_y, accent_fg, true);

    let sel_scale = selected.map(|id| settings.touch_scale_for(id));
    for (rect, act, label) in toolbar.buttons {
        let active = match act {
            EditorAction::SizeDown => sel_scale.is_some_and(|s| s > 0.61_f32),
            EditorAction::SizeUp => sel_scale.is_some_and(|s| s < 1.59_f32),
            EditorAction::ResetSelected => selected.is_some(),
            EditorAction::ResetAll | EditorAction::SaveDone => true,
        };
        let variant = match act {
            EditorAction::SaveDone => ore_ui::ButtonVariant::Primary,
            EditorAction::ResetAll => ore_ui::ButtonVariant::Danger,
            _ => ore_ui::ButtonVariant::Secondary,
        };
        let pressed = active
            && editor
                .toolbar_press
                .is_some_and(|(_, a)| a == act);
        ore_ui::button(
            batch,
            atlas,
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            label,
            variant,
            active,
            pressed,
            pressed,
        );
    }
}

/// Inside the creative screen's 9x5 item grid (GUI units).
fn in_creative_grid((x, y): (f32, f32), batch: &HudBatch) -> bool {
    let (ox, oy) = Game::creative_origin(batch);
    (ox + 9.0..ox + 9.0 + 9.0 * 18.0).contains(&x) && (oy + 18.0..oy + 18.0 + 5.0 * 18.0).contains(&y)
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

// ---------------------------------------------------------------------------
// Crisp 0px Ore UI Touch Chrome & Pixel-Art Icon Rendering (zero polygon discs)
// ---------------------------------------------------------------------------

/// Draw a crisp 0px Bedrock Ore UI touch button frame with 1-2px press depression.
/// Returns the vertical icon offset (`y_off`) to apply when drawing the centered icon.
fn draw_touch_button_chrome(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: Rect,
    opacity: f32,
    pressed: bool,
    toggled: bool,
    primary_accent: bool,
) -> f32 {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return 0.0;
    }
    let depress = if pressed {
        if rect.h >= 26.0 { 2.0 } else { 1.0 }
    } else {
        0.0
    };
    let y = rect.y + depress;
    let h = (rect.h - depress).max(4.0);
    let border_t = if rect.w >= 20.0 && h >= 20.0 { 2.0 } else { 1.0 };

    let bg_alpha = if pressed {
        (opacity + 0.18).min(0.96)
    } else if toggled {
        (opacity + 0.12).min(0.92)
    } else {
        (opacity * 0.78).clamp(0.18, 0.88)
    };
    let border_alpha = (opacity * 0.95).clamp(0.28, 0.98);

    let (face, bevel, lip, border) = if toggled {
        (
            ore_ui::scale_alpha(ore_ui::accent_face(), bg_alpha),
            ore_ui::scale_alpha(ore_ui::accent_bevel(), border_alpha),
            ore_ui::scale_alpha(ore_ui::accent_lip(), border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_OUTER, border_alpha),
        )
    } else if pressed && primary_accent {
        (
            ore_ui::scale_alpha(ore_ui::accent_active(), bg_alpha),
            ore_ui::scale_alpha(ore_ui::accent_bevel(), border_alpha),
            ore_ui::scale_alpha(ore_ui::accent_lip(), border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_OUTER, border_alpha),
        )
    } else if pressed {
        (
            ore_ui::scale_alpha(ore_ui::BG_PANEL_ELEVATED, bg_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_BEVEL_LIGHT, border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_BEVEL_DARK, border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_OUTER, border_alpha),
        )
    } else {
        (
            ore_ui::scale_alpha(ore_ui::BG_PANEL, bg_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_BEVEL_LIGHT, (opacity * 0.7_f32).clamp(0.18_f32, 0.85_f32)),
            ore_ui::scale_alpha(ore_ui::BORDER_BEVEL_DARK, border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_OUTER, border_alpha),
        )
    };

    if border_t >= 2.0_f32 {
        ore_ui::border_2px(batch, atlas, rect.x, y, rect.w, h, border);
    } else {
        ore_ui::border_1px(batch, atlas, rect.x, y, rect.w, h, border);
    }

    let ix = rect.x + border_t;
    let iy = y + border_t;
    let iw = (rect.w - border_t * 2.0_f32).max(0.0_f32);
    let ih = (h - border_t * 2.0_f32).max(0.0_f32);
    if iw > 0.0_f32 && ih > 0.0_f32 {
        let lip_h = if pressed { 1.0_f32 } else { 2.0_f32.min(ih) };
        let face_h = (ih - lip_h).max(0.0_f32);
        ore_ui::fill_argb(batch, atlas, ix, iy, iw, face_h, face);
        if face_h >= 1.0_f32 {
            ore_ui::fill_argb(batch, atlas, ix, iy, iw, 1.0_f32, bevel);
            if face_h > 1.0_f32 {
                ore_ui::fill_argb(batch, atlas, ix, iy + 1.0_f32, 1.0_f32, face_h - 1.0_f32, bevel);
            }
        }
        ore_ui::fill_argb(batch, atlas, ix, iy + face_h, iw, lip_h, lip);
        if toggled && iw >= 4.0_f32 && ih >= 4.0_f32 {
            ore_ui::fill_argb(
                batch,
                atlas,
                ix,
                iy + ih - 2.0_f32.min(ih),
                iw,
                2.0_f32.min(ih),
                ore_ui::scale_alpha(ore_ui::accent_bright(), border_alpha),
            );
        }
    }

    if pressed { depress * 0.5_f32 } else { -0.5_f32 }
}

/// Draw the Ore UI Context Interact Pill above the hotbar.
fn draw_context_pill(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: Rect,
    label: &str,
    opacity: f32,
    pressed: bool,
) {
    let depress = if pressed { 1.0_f32 } else { 0.0_f32 };
    let y = rect.y + depress;
    let h = (rect.h - depress).max(4.0_f32);
    let bg_alpha = (opacity + 0.18_f32).min(0.95_f32);
    let border_alpha = (opacity + 0.22_f32).min(0.98_f32);

    let (face, bevel, lip) = if pressed {
        (
            ore_ui::scale_alpha(ore_ui::accent_active(), bg_alpha),
            ore_ui::scale_alpha(ore_ui::accent_bevel(), border_alpha),
            ore_ui::scale_alpha(ore_ui::accent_lip(), border_alpha),
        )
    } else {
        (
            ore_ui::scale_alpha(ore_ui::BG_PANEL_DARK, bg_alpha),
            ore_ui::scale_alpha(ore_ui::accent_bright(), border_alpha),
            ore_ui::scale_alpha(ore_ui::BORDER_BEVEL_DARK, border_alpha),
        )
    };
    let border = ore_ui::scale_alpha(ore_ui::BORDER_OUTER, border_alpha);
    ore_ui::border_2px(batch, atlas, rect.x, y, rect.w, h, border);
    let iw = (rect.w - 4.0_f32).max(0.0_f32);
    let ih = (h - 4.0_f32).max(0.0_f32);
    if iw > 0.0_f32 && ih > 0.0_f32 {
        let lip_h = if pressed { 1.0_f32 } else { 2.0_f32.min(ih) };
        let face_h = (ih - lip_h).max(0.0_f32);
        ore_ui::fill_argb(batch, atlas, rect.x + 2.0_f32, y + 2.0_f32, iw, face_h, face);
        if face_h >= 1.0_f32 {
            ore_ui::fill_argb(batch, atlas, rect.x + 2.0_f32, y + 2.0_f32, iw, 1.0_f32, bevel);
        }
        ore_ui::fill_argb(batch, atlas, rect.x + 2.0_f32, y + 2.0_f32 + face_h, iw, lip_h, lip);
    }

    let tw = HudBatch::text_width(atlas, label);
    let tx = (rect.x + (rect.w - tw) * 0.5_f32).floor();
    let ty = (y + (h - 8.0_f32) * 0.5_f32 - if pressed { 0.0_f32 } else { 0.5_f32 }).floor();
    let text_argb = if pressed {
        ore_ui::accent_text()
    } else {
        ore_ui::TEXT_PRIMARY
    };
    let text_color = ore_ui::argb_to_abgr(ore_ui::scale_alpha(
        text_argb,
        (opacity + 0.25_f32).min(1.0_f32),
    ));
    batch.text(atlas, label, tx, ty, text_color, text_argb != ore_ui::TEXT_DARK);
}

/// Draw the crisp pixel square/octagonal Bedrock virtual joystick (zero polygon discs).
#[allow(clippy::too_many_arguments)]
fn draw_virtual_joystick(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    base: (f32, f32),
    knob: (f32, f32),
    base_half: f32,
    knob_half: f32,
    opacity: f32,
    active: bool,
) {
    let bx = (base.0 - base_half).floor();
    let by = (base.1 - base_half).floor();
    let bw = (base_half * 2.0).floor();
    let bh = bw;
    let notch = (base_half * 0.22).floor().clamp(3.0, 7.0);

    let base_fill = ore_ui::scale_alpha(
        ore_ui::BG_PANEL_DARK,
        if active {
            (opacity * 0.72).clamp(0.2, 0.85)
        } else {
            (opacity * 0.52).clamp(0.14, 0.72)
        },
    );
    let base_border = ore_ui::scale_alpha(
        ore_ui::BORDER_OUTER,
        (opacity * 0.9).clamp(0.25, 0.95),
    );
    let base_bevel = ore_ui::scale_alpha(
        ore_ui::BORDER_BEVEL_LIGHT,
        (opacity * 0.55).clamp(0.15, 0.75),
    );

    // Crisp chamfered pixel-octagon base composed purely of axis-aligned rects.
    ore_ui::fill_argb(batch, atlas, bx + notch, by, bw - notch * 2.0, bh, base_fill);
    ore_ui::fill_argb(batch, atlas, bx, by + notch, notch, bh - notch * 2.0, base_fill);
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - notch,
        by + notch,
        notch,
        bh - notch * 2.0,
        base_fill,
    );

    // 2px crisp outer border segments around the chamfered octagon.
    let t = 2.0;
    ore_ui::fill_argb(batch, atlas, bx + notch, by, bw - notch * 2.0, t, base_border);
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + notch,
        by + bh - t,
        bw - notch * 2.0,
        t,
        base_border,
    );
    ore_ui::fill_argb(batch, atlas, bx, by + notch, t, bh - notch * 2.0, base_border);
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - t,
        by + notch,
        t,
        bh - notch * 2.0,
        base_border,
    );
    // 4 pixel-stepped chamfer corner blocks.
    ore_ui::fill_argb(batch, atlas, bx + 2.0, by + 2.0, notch - 2.0, t, base_border);
    ore_ui::fill_argb(batch, atlas, bx + 2.0, by + 2.0, t, notch - 2.0, base_border);
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - notch,
        by + 2.0,
        notch - 2.0,
        t,
        base_border,
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - 2.0 - t,
        by + 2.0,
        t,
        notch - 2.0,
        base_border,
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + 2.0,
        by + bh - 2.0 - t,
        notch - 2.0,
        t,
        base_border,
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + 2.0,
        by + bh - notch,
        t,
        notch - 2.0,
        base_border,
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - notch,
        by + bh - 2.0 - t,
        notch - 2.0,
        t,
        base_border,
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + bw - 2.0 - t,
        by + bh - notch,
        t,
        notch - 2.0,
        base_border,
    );

    // Subtle top inner bevel + 4 cardinal directional pips inside the base.
    ore_ui::fill_argb(
        batch,
        atlas,
        bx + notch + 1.0,
        by + t,
        bw - (notch + 1.0) * 2.0,
        1.0,
        base_bevel,
    );
    let pip = ore_ui::scale_alpha(
        ore_ui::TEXT_SECONDARY,
        (opacity * 0.65).clamp(0.18, 0.8),
    );
    let cx = base.0.floor();
    let cy = base.1.floor();
    ore_ui::fill_argb(batch, atlas, cx - 2.0, by + 5.0, 4.0, 2.0, pip);
    ore_ui::fill_argb(batch, atlas, cx - 2.0, by + bh - 7.0, 4.0, 2.0, pip);
    ore_ui::fill_argb(batch, atlas, bx + 5.0, cy - 2.0, 2.0, 4.0, pip);
    ore_ui::fill_argb(batch, atlas, bx + bw - 7.0, cy - 2.0, 2.0, 4.0, pip);

    // Raised square Ore UI thumb knob.
    let kx = (knob.0 - knob_half).floor();
    let ky = (knob.1 - knob_half).floor();
    let kw = (knob_half * 2.0).floor();
    let knob_rect = Rect::new(kx, ky, kw, kw);
    draw_touch_button_chrome(batch, atlas, knob_rect, (opacity + 0.1).min(1.0), active, false, active);

    // Crisp center 4x4 grip pip on the knob.
    let grip = ore_ui::scale_alpha(
        if active {
            ore_ui::TEXT_PRIMARY
        } else {
            ore_ui::TEXT_SECONDARY
        },
        (opacity + 0.2).min(1.0),
    );
    ore_ui::fill_argb(
        batch,
        atlas,
        (knob.0 - 2.0).floor(),
        (knob.1 - 2.0 + if active { 1.0 } else { -0.5 }).floor(),
        4.0,
        4.0,
        grip,
    );
}

/// Draw the classic Minecraft PE / Bedrock cross D-Pad (plus subtle diagonal pads when moving).
fn draw_classic_dpad(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    dpad: &DPadLayout,
    active_dir: Option<DPadDir>,
    opacity: f32,
) {
    let show_diags = matches!(
        active_dir,
        Some(
            DPadDir::Up
                | DPadDir::UpLeft
                | DPadDir::UpRight
                | DPadDir::Left
                | DPadDir::Right
        )
    );
    let draw_pad = |batch: &mut HudBatch, rect: Rect, pressed: bool, icon: &[&str]| {
        let y_off = draw_touch_button_chrome(batch, atlas, rect, opacity, pressed, false, false);
        draw_pixel_icon(batch, atlas, rect, y_off, icon, opacity, pressed);
    };

    draw_pad(
        batch,
        dpad.up,
        matches!(active_dir, Some(DPadDir::Up | DPadDir::UpLeft | DPadDir::UpRight)),
        ICON_ARROW_UP,
    );
    draw_pad(
        batch,
        dpad.down,
        matches!(
            active_dir,
            Some(DPadDir::Down | DPadDir::DownLeft | DPadDir::DownRight)
        ),
        ICON_ARROW_DOWN,
    );
    draw_pad(
        batch,
        dpad.left,
        matches!(
            active_dir,
            Some(DPadDir::Left | DPadDir::UpLeft | DPadDir::DownLeft)
        ),
        ICON_ARROW_LEFT,
    );
    draw_pad(
        batch,
        dpad.right,
        matches!(
            active_dir,
            Some(DPadDir::Right | DPadDir::UpRight | DPadDir::DownRight)
        ),
        ICON_ARROW_RIGHT,
    );

    if show_diags {
        let diag_opacity = (opacity * 0.72).clamp(0.18, 0.85);
        let ul_pressed = active_dir == Some(DPadDir::UpLeft);
        let ur_pressed = active_dir == Some(DPadDir::UpRight);
        let y_ul = draw_touch_button_chrome(
            batch,
            atlas,
            dpad.up_left,
            diag_opacity,
            ul_pressed,
            false,
            false,
        );
        draw_pixel_icon(batch, atlas, dpad.up_left, y_ul, ICON_DIAG_UL, diag_opacity, ul_pressed);
        let y_ur = draw_touch_button_chrome(
            batch,
            atlas,
            dpad.up_right,
            diag_opacity,
            ur_pressed,
            false,
            false,
        );
        draw_pixel_icon(batch, atlas, dpad.up_right, y_ur, ICON_DIAG_UR, diag_opacity, ur_pressed);
    }
}

/// Crisp 0px pixel-aligned square corner reticle (used for Shift-Lock & Tap-Mode target).
fn draw_pixel_reticle(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    cx: f32,
    cy: f32,
    half: f32,
    fg_argb: u32,
    border_argb: u32,
) {
    let x0 = (cx - half).floor();
    let y0 = (cy - half).floor();
    let size = (half * 2.0 + 1.0).floor();
    let arm = (half * 0.55).floor().clamp(2.0, 5.0);

    // Outer dark 1px shadow frame on corners for contrast against bright skies/snow.
    let corners = [
        (x0, y0, arm, 1.0),
        (x0, y0, 1.0, arm),
        (x0 + size - arm, y0, arm, 1.0),
        (x0 + size - 1.0, y0, 1.0, arm),
        (x0, y0 + size - 1.0, arm, 1.0),
        (x0, y0 + size - arm, 1.0, arm),
        (x0 + size - arm, y0 + size - 1.0, arm, 1.0),
        (x0 + size - 1.0, y0 + size - arm, 1.0, arm),
    ];
    for (x, y, w, h) in corners {
        ore_ui::fill_argb(batch, atlas, x + 1.0, y + 1.0, w, h, border_argb);
    }
    for (x, y, w, h) in corners {
        ore_ui::fill_argb(batch, atlas, x, y, w, h, fg_argb);
    }
    // Center 1px pixel dot.
    ore_ui::fill_argb(batch, atlas, cx + 1.0, cy + 1.0, 1.0, 1.0, border_argb);
    ore_ui::fill_argb(batch, atlas, cx, cy, 1.0, 1.0, fg_argb);
}

fn draw_key_icon(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    key: Key,
    top_button_mode: u8,
    rect: Rect,
    y_off: f32,
    opacity: f32,
    active: bool,
) {
    let icon = match key {
        Key::Jump => ICON_JUMP,
        Key::Sneak => ICON_SNEAK,
        Key::Sprint => ICON_SPRINT,
        Key::Attack => ICON_ATTACK,
        Key::Use => ICON_USE,
        Key::FlyUp => ICON_FLY_UP,
        Key::FlyDown => ICON_FLY_DOWN,
        Key::Dismount => ICON_DISMOUNT,
        Key::SwapOffhand => ICON_SWAP_OFFHAND,
        Key::PickBlock => ICON_PICK_BLOCK,
        Key::Inventory => ICON_INVENTORY,
        Key::Pause => ICON_PAUSE,
        Key::Chat => ICON_CHAT,
        Key::View => ICON_PERSPECTIVE,
        Key::Lock => ICON_SHIFT_LOCK,
        Key::Players => match top_button_mode {
            1 => ICON_DEBUG,
            2 => ICON_SCREENSHOT,
            3 => ICON_HIDE_HUD,
            4 => ICON_DROP,
            _ => ICON_PLAYERS,
        },
        Key::ContextInteract => return,
    };
    draw_pixel_icon(batch, atlas, rect, y_off, icon, opacity, active);
}

/// Render a crisp pixel-art bitmap (`'#'` = lit pixel) centered inside `rect` using `HudBatch::fill`.
fn draw_pixel_icon(
    batch: &mut HudBatch,
    atlas: &HudAtlas,
    rect: Rect,
    y_off: f32,
    rows: &[&str],
    opacity: f32,
    active: bool,
) {
    let grid_h = rows.len() as f32;
    let grid_w = rows.first().map_or(0, |r| r.len()) as f32;
    if grid_w <= 0.0 || grid_h <= 0.0 {
        return;
    }
    let inner_w = (rect.w - 8.0).max(grid_w);
    let inner_h = (rect.h - 8.0).max(grid_h);
    let px = ((inner_w / grid_w).min(inner_h / grid_h)).floor().clamp(1.0, 3.0);
    let ox = (rect.x + (rect.w - grid_w * px) * 0.5).floor();
    let oy = (rect.y + (rect.h - grid_h * px) * 0.5 + y_off).floor();

    let fg = ore_ui::scale_alpha(
        ore_ui::TEXT_PRIMARY,
        if active {
            (opacity + 0.28).min(1.0)
        } else {
            (opacity + 0.18).min(0.98)
        },
    );
    let shadow = ore_ui::scale_alpha(ore_ui::BORDER_OUTER, (opacity * 0.9).clamp(0.25, 0.95));

    for (ry, row) in rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                let x = ox + rx as f32 * px;
                let y = oy + ry as f32 * px;
                ore_ui::fill_argb(batch, atlas, x + 1.0, y + 1.0, px, px, shadow);
            }
        }
    }
    for (ry, row) in rows.iter().enumerate() {
        for (rx, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                let x = ox + rx as f32 * px;
                let y = oy + ry as f32 * px;
                ore_ui::fill_argb(batch, atlas, x, y, px, px, fg);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Authentic Minecraft Bedrock Crisp Pixel-Art Icon Bitmaps (9x9 grids)
// ---------------------------------------------------------------------------

const ICON_ARROW_UP: &[&str] = &[
    ".........",
    "....#....",
    "...###...",
    "..#####..",
    ".#######.",
    "...###...",
    "...###...",
    "...###...",
    ".........",
];

const ICON_ARROW_DOWN: &[&str] = &[
    ".........",
    "...###...",
    "...###...",
    "...###...",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
    ".........",
];

const ICON_ARROW_LEFT: &[&str] = &[
    ".........",
    "....#....",
    "...##....",
    "..######.",
    ".#######.",
    "..######.",
    "...##....",
    "....#....",
    ".........",
];

const ICON_ARROW_RIGHT: &[&str] = &[
    ".........",
    "....#....",
    "....##...",
    ".######..",
    ".#######.",
    ".######..",
    "....##...",
    "....#....",
    ".........",
];

const ICON_DIAG_UL: &[&str] = &[
    ".........",
    ".#####...",
    ".####....",
    ".#####...",
    ".##.###..",
    ".#...###.",
    "......##.",
    ".........",
    ".........",
];

const ICON_DIAG_UR: &[&str] = &[
    ".........",
    "...#####.",
    "....####.",
    "...#####.",
    "..###.##.",
    ".###...#.",
    ".##......",
    ".........",
    ".........",
];

/// Upward Jump chevron + ground bar.
const ICON_JUMP: &[&str] = &[
    "....#....",
    "...###...",
    "..##.##..",
    ".##...##.",
    "##.....##",
    ".........",
    "..#####..",
    "..#####..",
    ".........",
];

/// Bedrock crouching diamond / sneak pose icon.
const ICON_SNEAK: &[&str] = &[
    "...###...",
    "...###...",
    ".........",
    "..#####..",
    ".##.#.##.",
    ".#..#..#.",
    "..##.##..",
    "..#...#..",
    ".##...##.",
];

/// Double forward chevron Sprint icon.
const ICON_SPRINT: &[&str] = &[
    ".........",
    ".##..##..",
    "..##..##.",
    "...##..##",
    "....##..#",
    "...##..##",
    "..##..##.",
    ".##..##..",
    ".........",
];

/// Classic pixel Minecraft Sword (Attack).
const ICON_ATTACK: &[&str] = &[
    "......###",
    ".....####",
    "....####.",
    "...####..",
    ".#.##....",
    "..###....",
    ".#####...",
    "##..#....",
    "##.......",
];

/// Isometric pixel Cube / Block (Use / Place).
const ICON_USE: &[&str] = &[
    "....#....",
    "..#####..",
    ".#######.",
    ".###.###.",
    ".##.#.##.",
    ".##.#.##.",
    ".##.#.##.",
    "..##.##..",
    "....#....",
];

/// Double upward Fly Up chevrons.
const ICON_FLY_UP: &[&str] = &[
    "....#....",
    "...###...",
    "..##.##..",
    ".##...##.",
    "....#....",
    "...###...",
    "..##.##..",
    ".##...##.",
    ".........",
];

/// Double downward Fly Down chevrons.
const ICON_FLY_DOWN: &[&str] = &[
    ".........",
    ".##...##.",
    "..##.##..",
    "...###...",
    "....#....",
    ".##...##.",
    "..##.##..",
    "...###...",
    "....#....",
];

/// Dismount exit-vehicle arrow icon.
const ICON_DISMOUNT: &[&str] = &[
    ".#######.",
    ".#.....#.",
    ".#..#..#.",
    "....#....",
    "..#####..",
    "...###...",
    "....#....",
    ".#######.",
    ".........",
];

/// Opposing Swap Offhand arrows.
const ICON_SWAP_OFFHAND: &[&str] = &[
    ".....#...",
    "......##.",
    ".########",
    "......##.",
    ".....#...",
    "...#.....",
    ".##......",
    "########.",
    ".##......",
];

/// Pick Block eyedropper / pipette icon.
const ICON_PICK_BLOCK: &[&str] = &[
    "......##.",
    ".....####",
    "....####.",
    ".....##..",
    "...###...",
    "..###....",
    ".###.....",
    ".##......",
    "#........",
];

/// Three crisp 2x2 pixel squares for Inventory (`...`).
const ICON_INVENTORY: &[&str] = &[
    "........",
    "........",
    "........",
    "##.##.##",
    "##.##.##",
    "........",
    "........",
    "........",
];

/// Pause (`||`) two crisp vertical bars.
const ICON_PAUSE: &[&str] = &[
    ".........",
    ".##...##.",
    ".##...##.",
    ".##...##.",
    ".##...##.",
    ".##...##.",
    ".##...##.",
    ".##...##.",
    ".........",
];

/// Chat speech bubble icon.
const ICON_CHAT: &[&str] = &[
    ".........",
    ".#######.",
    "##.....##",
    "##.###.##",
    "##.....##",
    ".#######.",
    "..##.....",
    ".##......",
    ".........",
];

/// Camera / Perspective toggle icon.
const ICON_PERSPECTIVE: &[&str] = &[
    ".........",
    "...###...",
    ".#######.",
    "##..#..##",
    "##.#.#.##",
    "##..#..##",
    ".#######.",
    ".........",
    ".........",
];

/// Shift-Lock reticle + center lock square icon.
const ICON_SHIFT_LOCK: &[&str] = &[
    "....#....",
    "..#####..",
    ".##...##.",
    ".#.###.#.",
    "##.###.##",
    ".#.###.#.",
    ".##...##.",
    "..#####..",
    "....#....",
];

/// Player List icon (head + 3 rows).
const ICON_PLAYERS: &[&str] = &[
    ".........",
    ".##.####.",
    ".##......",
    ".........",
    ".##.####.",
    ".##......",
    ".........",
    ".##.####.",
    ".........",
];

/// Debug overlay (F3) icon.
const ICON_DEBUG: &[&str] = &[
    ".........",
    "####.###.",
    "#......#.",
    "###..###.",
    "#......#.",
    "#....###.",
    ".........",
    "#########",
    ".........",
];

/// Screenshot (F2) viewfinder shutter icon.
const ICON_SCREENSHOT: &[&str] = &[
    "###...###",
    "#.......#",
    "#..###..#",
    "..##.##..",
    "..#.#.#..",
    "..##.##..",
    "#..###..#",
    "#.......#",
    "###...###",
];

/// Hide HUD (F1) eye icon.
const ICON_HIDE_HUD: &[&str] = &[
    ".........",
    "..#####..",
    ".##...##.",
    "##.###.##",
    "#.##.##.#",
    "##.###.##",
    ".##...##.",
    "..#####..",
    ".........",
];

/// Drop Item (Q) icon.
const ICON_DROP: &[&str] = &[
    "...###...",
    "...###...",
    "...###...",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
    ".#######.",
    ".........",
];
