//! The input handling every survival and container screen shares
//! (`AbstractContainerScreen.mouseClicked` / `mouseReleased`): which slot id
//! a click targets (-999 outside the window, `hasClickedOutside` with the
//! recipe book's own rule) and which `ContainerInput` it sends. Shift is
//! the event's own modifiers (`InputWithModifiers.hasShiftDown`: the
//! physical Shift keys, never the remapped or toggled sneak key). The
//! keyboard's hotbar and off-hand keys are the same screen's
//! (`checkHotbarKeyPressed`).

use crate::menu::Input;

/// The screen's window: `leftPos`, `topPos`, `imageWidth`, `imageHeight`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Image {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// The recipe book of an `AbstractRecipeBookScreen`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Book {
    /// `RecipeBookComponent.isVisible`.
    pub visible: bool,
    /// `selectedTab.isHoveredOrFocused()`.
    pub selected_tab_hovered: bool,
}

/// `RecipeBookComponent.IMAGE_WIDTH`.
const BOOK_WIDTH: i32 = 147;

fn outside(mx: f64, my: f64, image: Image) -> bool {
    mx < f64::from(image.left)
        || my < f64::from(image.top)
        || mx >= f64::from(image.left + image.width)
        || my >= f64::from(image.top + image.height)
}

/// `AbstractContainerScreen.hasClickedOutside`, or
/// `AbstractRecipeBookScreen.hasClickedOutside` when the screen has a book
/// (`RecipeBookComponent.hasClickedOutside`: a click on the book, or with
/// its selected tab hovered, is not outside).
pub fn clicked_outside(mx: f64, my: f64, image: Image, book: Option<Book>) -> bool {
    let out = outside(mx, my, image);
    let Some(book) = book else {
        return out;
    };
    let book_outside = !book.visible || {
        let on_book = f64::from(image.left - BOOK_WIDTH) < mx
            && mx < f64::from(image.left)
            && f64::from(image.top) < my
            && my < f64::from(image.top + image.height);
        out && !on_book && !book.selected_tab_hovered
    };
    book_outside && out
}

/// What a click points at: a slot, outside the window (slot id -999), or
/// neither (slot id -1).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target<S> {
    Slot(S),
    Outside,
    Nothing,
}

impl<S> Target<S> {
    /// Outside wins over a hovered slot, as in `mouseClicked`.
    pub fn of(slot: Option<S>, outside: bool) -> Self {
        match slot {
            _ if outside => Self::Outside,
            Some(s) => Self::Slot(s),
            None => Self::Nothing,
        }
    }
}

/// The left, right and middle buttons (SDL's 1, 3 and 2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Button {
    Left,
    Right,
    Middle,
}

impl Button {
    /// `getContainerClickButton`: the button a menu click carries.
    pub fn menu_button(self) -> i32 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Middle => 2,
        }
    }
}

/// `AbstractContainerScreen.mouseClicked`'s double click: the same slot and
/// the same button within 250 ms (`MouseHandler`'s `doubleClick`), with
/// `lastClickSlot` replaced by every click that reaches the container logic —
/// `None` for a click outside the window, which ends the chain.
pub fn double_click(
    last: &mut Option<(std::time::Instant, Option<usize>, bool)>,
    slot: Option<usize>,
    right: bool,
    now: std::time::Instant,
) -> bool {
    let double = last.is_some_and(|(at, was_slot, was_right)| {
        was_slot == slot && was_right == right && now.duration_since(at).as_millis() < 250
    });
    *last = Some((now, slot, right));
    double
}

/// The input state `mouseClicked`/`mouseReleased` keep between events.
#[derive(Clone, Debug)]
pub struct Clicks {
    /// `isQuickCrafting` with `quickCraftingButton`.
    quick_crafting: Option<Button>,
    skip_next_release: bool,
}

impl Default for Clicks {
    fn default() -> Self {
        Self {
            quick_crafting: None,
            // AbstractContainerScreen's constructor: `this.skipNextRelease =
            // true`. The release of the click that opened the screen (a chest
            // right-click opens it on the server's answer) is not a click on
            // the slot now under the pointer.
            skip_next_release: true,
        }
    }
}

/// What a release does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Release {
    /// `slotClicked` with this input on the release's target.
    Click(Input),
    /// `quickCraftToSlots` over the dragged slots.
    QuickCraft,
    Nothing,
}

impl Clicks {
    /// A quick craft drag in progress, and the button that started it.
    pub fn quick_crafting(&self) -> Option<Button> {
        self.quick_crafting
    }

    /// A press another screen control handled (such as a book button or
    /// double click's `PICKUP_ALL`): its release clicks nothing more.
    pub fn skip_release(&mut self) {
        self.quick_crafting = None;
        self.skip_next_release = true;
    }

    /// The screen that takes the pointer over starts with its own state:
    /// `AbstractContainerScreen` holds `isQuickCrafting` and the drag it
    /// belongs to on the screen, so a screen that opens (or closes) drops
    /// them. A press whose release never arrived -- the pointer left the
    /// window -- would otherwise keep the drag running, and `press` answers
    /// `None` for every later press, so the quick move and the clicks go
    /// dead on every screen after it.
    pub fn cancel_drag(&mut self) {
        self.quick_crafting = None;
        // A fresh `AbstractContainerScreen` starts with `skipNextRelease`
        // true, so the next release without a press is swallowed.
        self.skip_next_release = true;
    }

    /// `mouseClicked` (no double click): the `slotClicked` input it sends on
    /// `target`, if any. A press holding a stack starts a quick craft drag
    /// instead. `cloning` is `keyPickItem` with infinite materials.
    pub fn press<S>(
        &mut self,
        target: &Target<S>,
        button: Button,
        carried_empty: bool,
        shift: bool,
        cloning: bool,
    ) -> Option<Input> {
        self.skip_next_release = false;
        if button == Button::Middle && !cloning {
            return None;
        }
        if matches!(target, Target::Nothing) || self.quick_crafting.is_some() {
            return None;
        }
        if !carried_empty {
            self.quick_crafting = Some(button);
            return None;
        }
        self.skip_next_release = true;
        Some(if cloning {
            Input::Clone
        } else if shift && !matches!(target, Target::Outside) {
            Input::QuickMove
        } else if matches!(target, Target::Outside) {
            Input::Throw
        } else {
            Input::Pickup
        })
    }

    /// `mouseReleased` (no double click). `dragged` is whether the quick
    /// craft drag collected any slots; `pick_item` is the release of the
    /// `keyPickItem` button.
    pub fn release<S>(
        &mut self,
        target: &Target<S>,
        button: Button,
        carried_empty: bool,
        dragged: bool,
        shift: bool,
        pick_item: bool,
    ) -> Release {
        if self.quick_crafting.is_some_and(|b| b != button) {
            self.quick_crafting = None;
            self.skip_next_release = true;
            return Release::Nothing;
        }
        if self.skip_next_release {
            self.skip_next_release = false;
            return Release::Nothing;
        }
        let quick_crafting = self.quick_crafting.take().is_some();
        if quick_crafting && dragged {
            Release::QuickCraft
        } else if carried_empty {
            Release::Nothing
        } else if pick_item {
            Release::Click(Input::Clone)
        } else if shift && !matches!(target, Target::Outside) {
            Release::Click(Input::QuickMove)
        } else {
            Release::Click(Input::Pickup)
        }
    }
}

/// A key `AbstractContainerScreen.checkHotbarKeyPressed` acts on: one of the
/// nine hotbar slots (`keyHotbarSlots`) or the off hand (`keySwapOffhand`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HotbarKey {
    /// `key.hotbar.N`, in `0..9`.
    Slot(usize),
    /// `key.swapOffhand`, the menu's button 40.
    Offhand,
}

/// What `AbstractContainerScreen.checkHotbarKeyPressed` answers: the menu
/// button of the SWAP click, or `None` when the screen refuses it. The whole
/// method is gated on `this.menu.getCarried().isEmpty() && this.hoveredSlot
/// != null`, so a carried stack sends nothing; without that guard the
/// server's SWAP would move the hotbar slot into the slot under the cursor
/// while the stack stays on the cursor.
pub fn hotbar_swap(hovered: Option<HotbarKey>, carried_empty: bool) -> Option<i32> {
    if !carried_empty {
        return None;
    }
    Some(match hovered? {
        HotbarKey::Slot(slot) => i32::try_from(slot).ok()?,
        HotbarKey::Offhand => 40,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const INV: Image = Image {
        left: 100,
        top: 50,
        width: 176,
        height: 166,
    };

    #[test]
    fn window_edges() {
        assert!(!clicked_outside(100.0, 50.0, INV, None));
        assert!(clicked_outside(99.9, 60.0, INV, None));
        assert!(clicked_outside(276.0, 60.0, INV, None));
        assert!(!clicked_outside(275.9, 215.9, INV, None));
    }

    #[test]
    fn the_open_book_is_not_outside() {
        let book = Book {
            visible: true,
            selected_tab_hovered: false,
        };
        assert!(!clicked_outside(10.0, 100.0, INV, Some(book)));
        assert!(clicked_outside(-60.0, 100.0, INV, Some(book)));
        assert!(!clicked_outside(
            -60.0,
            100.0,
            INV,
            Some(Book {
                selected_tab_hovered: true,
                ..book
            })
        ));
        let closed = Book {
            visible: false,
            ..book
        };
        assert!(clicked_outside(10.0, 100.0, INV, Some(closed)));
    }

    #[test]
    fn a_carried_stack_thrown_outside() {
        let mut clicks = Clicks::default();
        let out = Target::<usize>::Outside;
        assert_eq!(clicks.press(&out, Button::Left, false, false, false), None);
        assert_eq!(
            clicks.release(&out, Button::Left, false, false, false, false),
            Release::Click(Input::Pickup)
        );
        // Shift never quick-moves outside, and an empty hand throws nothing.
        assert_eq!(
            clicks.press(&out, Button::Right, true, true, false),
            Some(Input::Throw)
        );
        assert_eq!(
            clicks.release(&out, Button::Right, true, false, true, false),
            Release::Nothing
        );
    }

    #[test]
    fn a_recipe_book_click_does_not_throw_a_carried_stack_after_the_layout_shifts() {
        let mut clicks = Clicks::default();
        let button = Target::<usize>::Nothing;
        // The book button consumes the press while the player carries a stack.
        assert_eq!(
            clicks.press(&button, Button::Left, false, false, false),
            None
        );
        clicks.skip_release();

        // Closing the book shifts the inventory before mouseReleased tests the
        // pointer again; it may now look like an outside click.
        assert_eq!(
            clicks.release(
                &Target::<usize>::Outside,
                Button::Left,
                false,
                false,
                false,
                false,
            ),
            Release::Nothing
        );
    }

    #[test]
    fn a_creative_page_release_does_not_throw_a_carried_stack() {
        let mut clicks = Clicks::default();
        let out = Target::<usize>::Outside;
        clicks.skip_release();
        assert_eq!(
            clicks.release(&out, Button::Left, false, false, false, false),
            Release::Nothing
        );
    }

    #[test]
    fn another_button_cancels_the_drag() {
        let mut clicks = Clicks::default();
        let slot = Target::Slot(3);
        clicks.press(&slot, Button::Left, false, false, false);
        assert_eq!(
            clicks.release(&slot, Button::Right, false, true, false, false),
            Release::Nothing
        );
        assert_eq!(
            clicks.release(&slot, Button::Left, false, true, false, false),
            Release::Nothing
        );
        assert_eq!(
            clicks.release(&slot, Button::Left, false, true, true, false),
            Release::Click(Input::QuickMove)
        );
    }

    /// A press whose release never arrives (the pointer left the window, or
    /// the screen closed first) leaves `isQuickCrafting` set; the next screen
    /// starts with its own state, as `AbstractContainerScreen` does, so the
    /// reset the game runs on open/close makes clicks work again.
    #[test]
    fn a_lost_release_does_not_wedge_the_next_screen() {
        let mut clicks = Clicks::default();
        let slot = Target::<usize>::Slot(3);
        // Pressed with a stack carried: a quick craft drag starts, and its
        // release is lost.
        assert_eq!(clicks.press(&slot, Button::Left, false, false, false), None);
        assert!(clicks.quick_crafting().is_some());
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            None,
            "the stuck drag swallows the next press"
        );
        // A new screen: fresh state, so the press is a normal click again.
        clicks = Clicks::default();
        assert!(clicks.quick_crafting().is_none());
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            Some(Input::Pickup)
        );
    }

    /// #1737: a press whose release never arrives (the pointer left the
    /// window) leaves `isQuickCrafting` set, and `press` answers `None` for
    /// every later press, so the Shift quick move and the clicks on the
    /// inventory go dead. The drag belongs to the screen that has it
    /// (`AbstractContainerScreen` holds `isQuickCrafting`), so the screen
    /// that takes the pointer over drops it and the quick move works again.
    #[test]
    fn a_lost_release_does_not_wedge_the_quick_move() {
        let mut clicks = Clicks::default();
        let slot = Target::<usize>::Slot(3);
        // Pressed with a stack carried: a quick craft drag starts, and its
        // release never arrives.
        assert_eq!(clicks.press(&slot, Button::Left, false, false, false), None);
        assert!(clicks.quick_crafting().is_some());
        // The stuck drag swallows the next press: the Shift quick move stops
        // working and the inventory stops answering.
        assert_eq!(clicks.press(&slot, Button::Right, true, true, false), None);
        // The screen that takes the pointer over starts with its own state.
        clicks.cancel_drag();
        assert!(clicks.quick_crafting().is_none());
        // The quick move works again.
        assert_eq!(
            clicks.press(&slot, Button::Right, true, true, false),
            Some(Input::QuickMove)
        );
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            Some(Input::Pickup)
        );
    }

    /// `AbstractContainerScreen`'s constructor sets `skipNextRelease = true`:
    /// a release with no press before it on this screen clicks nothing. This
    /// is the release of the click that opened the screen (the server's
    /// answer to a chest's right-click comes after the button went up), over
    /// the slot now under the pointer. A carried stack is what makes the
    /// release click, so that is the hand it is tested with.
    #[test]
    fn a_release_before_any_press_clicks_nothing() {
        let slot = Target::<usize>::Slot(0);
        let mut clicks = Clicks::default();
        assert_eq!(
            clicks.release(&slot, Button::Left, false, false, false, false),
            Release::Nothing
        );
        // A press and release are a normal click again.
        assert_eq!(clicks.press(&slot, Button::Left, false, false, false), None);
        assert_eq!(
            clicks.release(&slot, Button::Left, false, false, false, false),
            Release::Click(Input::Pickup)
        );
    }

    /// A screen that takes the pointer over starts as a fresh
    /// `AbstractContainerScreen` does: `cancel_drag` drops the old drag and
    /// leaves `skipNextRelease` true, so the opening click's release (a
    /// carried stack is what would click) does nothing.
    #[test]
    fn a_screen_that_takes_the_pointer_over_swallows_its_first_release() {
        let slot = Target::<usize>::Slot(3);
        let mut clicks = Clicks::default();
        // The old screen's press with a stack carried left a drag behind.
        clicks.press(&slot, Button::Left, false, false, false);
        clicks.cancel_drag();
        assert_eq!(
            clicks.release(&slot, Button::Left, false, false, false, false),
            Release::Nothing
        );
    }

    /// `AbstractContainerScreen.mouseClicked`: `this.lastClickSlot = slot`
    /// runs for every click that reaches the container logic, and
    /// `doubleclick` is the same slot and button within `MouseHandler`'s
    /// 250 ms. A click outside is a click on no slot (`null`), so the next
    /// click on a real slot is not a double click.
    #[test]
    fn a_click_on_no_slot_ends_the_double_click_chain() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut last = None;
        let at = |ms| start + Duration::from_millis(ms);
        assert!(!double_click(&mut last, Some(4), false, at(0)));
        assert!(double_click(&mut last, Some(4), false, at(100)));
        // The click outside records null: the slot under the pointer is no
        // longer the last click's slot.
        assert!(!double_click(&mut last, None, false, at(120)));
        assert!(!double_click(&mut last, Some(4), false, at(140)));
        // The same slot from another button is not the same double click.
        assert!(!double_click(&mut last, Some(4), true, at(150)));
        assert!(double_click(&mut last, Some(4), true, at(200)));
        // Over 250 ms is two clicks, not a double click.
        assert!(!double_click(&mut last, Some(4), true, at(500)));
    }

    /// `AbstractContainerScreen.checkHotbarKeyPressed`:
    /// `this.menu.getCarried().isEmpty() && this.hoveredSlot != null` gates
    /// the off hand and the nine hotbar slots alike. A stack on the cursor
    /// refuses the key (the menu's SWAP does not look at the carried stack
    /// and would move the hotbar slot into the hovered one); so does no
    /// hovered slot.
    #[test]
    fn a_carried_stack_refuses_the_container_hotbar_keys() {
        for carried_empty in [false, true] {
            for slot in 0..9 {
                let key = HotbarKey::Slot(slot);
                assert_eq!(
                    hotbar_swap(Some(key), carried_empty),
                    carried_empty.then_some(slot as i32)
                );
            }
            assert_eq!(
                hotbar_swap(Some(HotbarKey::Offhand), carried_empty),
                carried_empty.then_some(40)
            );
        }
        assert_eq!(hotbar_swap(None, true), None);
        assert_eq!(hotbar_swap(None, false), None);
    }
}

// ---------------------------------------------------------------------------
// Shared Mobile Bedrock Ore UI Container Chrome, Pocket/Classic Layout & Split
// ---------------------------------------------------------------------------

/// Height of the mobile Ore UI container header bar (in GUI units).
pub const MOBILE_HEADER_H: f32 = 22.0;
/// Height of the mobile Ore UI bottom action bar (`Quick Move`, `Drop`, `Drop 1`).
pub const MOBILE_TOOLBAR_H: f32 = 22.0;
/// Outer padding around the container interior inside the Ore UI panel.
pub const MOBILE_PANEL_PAD: f32 = 4.0;
/// Duration (seconds) over which a mobile long-press fills the split-stack bar
/// from 1 item to the full stack.
pub const SPLIT_FILL_SECS: f32 = 0.90;

/// Whether the active mobile UI profile is Pocket (`0`) rather than Classic (`1`).
pub fn is_pocket_ui() -> bool {
    horizon_client_render::ore_ui::mobile_ui_active() && horizon_client_render::ore_ui::ui_profile() == 0
}

/// Safe-area-aware container origin `(ox, oy)` for a container whose inner
/// texture/slot area is `content_w x content_h` plus an optional horizontal
/// `shift_x` (e.g. desktop recipe book shift).
///
/// Desktop mode (`!ore_ui::mobile_ui_active()`) returns the vanilla centered
/// origin unchanged. Mobile mode respects `ore_ui::safe_insets_gui(scale)`,
/// reserves space for the Ore UI header bar and bottom action toolbar, and
/// differentiates Pocket (`ui_profile == 0`) vs Classic (`ui_profile == 1`).
pub fn mobile_container_origin(
    batch: &horizon_client_render::hud::HudBatch,
    content_w: f32,
    content_h: f32,
    shift_x: f32,
) -> (f32, f32) {
    if !horizon_client_render::ore_ui::mobile_ui_active() {
        let (x, y) = batch.centered_origin(content_w, content_h);
        return (x + shift_x, y);
    }
    let insets = horizon_client_render::ore_ui::safe_insets_gui(batch.scale);
    let [cx, cy, cw, ch] = insets.content_rect(batch.width, batch.height);
    let pad = MOBILE_PANEL_PAD;
    let total_w = content_w + pad * 2.0;
    let total_h = content_h + MOBILE_HEADER_H + MOBILE_TOOLBAR_H + pad * 3.0;

    let min_ox = cx + pad + 2.0;
    let max_ox = (cx + cw - content_w - pad - 2.0).max(min_ox);
    let base_ox = cx + ((cw - total_w) * 0.5).floor() + pad + shift_x;
    let ox = base_ox.clamp(min_ox, max_ox).floor();

    let min_oy = cy + MOBILE_HEADER_H + pad + 2.0;
    let max_oy = (cy + ch - content_h - MOBILE_TOOLBAR_H - pad * 2.0 - 2.0).max(min_oy);
    // Pocket UI sits slightly higher to leave generous room below for the
    // Ore UI action toolbar and tap item tooltip banner; Classic stays centered.
    let vertical_bias = if is_pocket_ui() { 0.42 } else { 0.5 };
    let base_oy = cy + ((ch - total_h).max(0.0) * vertical_bias).floor() + MOBILE_HEADER_H + pad;
    let oy = base_oy.clamp(min_oy, max_oy).floor();
    (ox, oy)
}

/// Geometry of the shared mobile Bedrock Ore UI chrome surrounding a container.
#[derive(Clone, Copy, Debug)]
pub struct MobileChrome {
    /// Outer Ore UI `panel` bounds `[x, y, w, h]`.
    pub panel: [f32; 4],
    /// Top Ore UI `header_bar` bounds `[x, y, w, h]`.
    pub header: [f32; 4],
    /// Top-right `close_button` (`X`) bounds `[x, y, w, h]`.
    pub close: [f32; 4],
    /// `Quick Move` toggle button bounds `[x, y, w, h]`.
    pub quick_move: [f32; 4],
    /// `Drop` (drop carried/selected stack) button bounds `[x, y, w, h]`.
    pub drop_stack: [f32; 4],
    /// `Drop 1` (drop single item) button bounds `[x, y, w, h]`.
    pub drop_one: [f32; 4],
}

/// Actions triggered by tapping the shared mobile Ore UI container chrome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromeAction {
    Close,
    ToggleQuickMove,
    DropStack,
    DropOne,
}

/// Compute the shared mobile Ore UI chrome rects around a container interior
/// positioned at `(ox, oy)` with size `(content_w, content_h)`.
pub fn mobile_chrome_layout(
    ox: f32,
    oy: f32,
    content_w: f32,
    content_h: f32,
) -> MobileChrome {
    let pad = MOBILE_PANEL_PAD;
    let px = (ox - pad).floor();
    let py = (oy - MOBILE_HEADER_H - pad).floor();
    let pw = (content_w + pad * 2.0).floor();
    let ph = (content_h + MOBILE_HEADER_H + MOBILE_TOOLBAR_H + pad * 3.0).floor();

    let header = [px + 2.0, py + 2.0, (pw - 4.0).max(0.0), MOBILE_HEADER_H - 2.0];
    let close_size = 18.0;
    let close = [
        (px + pw - close_size - 4.0).floor(),
        (py + 3.0).floor(),
        close_size,
        close_size,
    ];

    let bar_y = (oy + content_h + pad).floor();
    let bar_h = (MOBILE_TOOLBAR_H - 2.0).max(16.0);
    let gap = 4.0;
    let usable_w = content_w.max(120.0);
    let qm_w = (usable_w * 0.50).floor().clamp(84.0, 102.0);
    let rem = (usable_w - qm_w - gap * 2.0).max(40.0);
    let drop_w = (rem * 0.46).floor().max(28.0);
    let drop1_w = (rem - drop_w).floor().max(28.0);

    let quick_move = [ox.floor(), bar_y, qm_w, bar_h];
    let drop_stack = [(ox + qm_w + gap).floor(), bar_y, drop_w, bar_h];
    let drop_one = [(ox + qm_w + gap + drop_w + gap).floor(), bar_y, drop1_w, bar_h];

    MobileChrome {
        panel: [px, py, pw, ph],
        header,
        close,
        quick_move,
        drop_stack,
        drop_one,
    }
}

/// Draw the Ore UI backdrop and outer container panel frame behind the
/// container interior.
pub fn draw_mobile_chrome_bg(
    batch: &mut horizon_client_render::hud::HudBatch,
    atlas: &horizon_client_render::hud::HudAtlas,
    chrome: &MobileChrome,
    title: &str,
) {
    use horizon_client_render::ore_ui;
    ore_ui::screen_backdrop(batch, atlas, true);
    let [px, py, pw, ph] = chrome.panel;
    ore_ui::panel(batch, atlas, px, py, pw, ph, true);
    let [hx, hy, hw, hh] = chrome.header;
    ore_ui::header_bar(batch, atlas, hx, hy, hw, hh, title, false);
    if is_pocket_ui() && hw > 4.0 {
        // Subtle Pocket UI accent strip beneath the header bar.
        ore_ui::fill_argb(batch, atlas, hx, hy + hh - 2.0, hw, 2.0, ore_ui::accent_face());
    }
}

/// Draw the interactive Ore UI container chrome controls (top-right `X` close
/// button and bottom `Quick Move` / `Drop` / `Drop 1` action bar) on top of
/// the container frame.
pub fn draw_mobile_chrome_controls(
    batch: &mut horizon_client_render::hud::HudBatch,
    atlas: &horizon_client_render::hud::HudAtlas,
    chrome: &MobileChrome,
    cursor: (f32, f32),
    quick_move_on: bool,
    can_drop: bool,
) {
    use horizon_client_render::ore_ui::{self, ButtonVariant};
    let [cx, cy, cw, ch] = chrome.close;
    let close_hover = ore_ui::rect_contains_touch(cx, cy, cw, ch, cursor.0, cursor.1);
    ore_ui::close_button(batch, atlas, cx, cy, cw, close_hover, false);

    let [qx, qy, qw, qh] = chrome.quick_move;
    let qm_hover = ore_ui::rect_contains_touch(qx, qy, qw, qh, cursor.0, cursor.1);
    let qm_label = if quick_move_on {
        "Quick Move: ON"
    } else {
        "Quick Move"
    };
    let qm_variant = if quick_move_on {
        ButtonVariant::Primary
    } else {
        ButtonVariant::Secondary
    };
    ore_ui::button(batch, atlas, qx, qy, qw, qh, qm_label, qm_variant, true, qm_hover, false);

    let [dx, dy, dw, dh] = chrome.drop_stack;
    let drop_hover =
        can_drop && ore_ui::rect_contains_touch(dx, dy, dw, dh, cursor.0, cursor.1);
    ore_ui::button(
        batch,
        atlas,
        dx,
        dy,
        dw,
        dh,
        "Drop",
        if can_drop {
            ButtonVariant::Danger
        } else {
            ButtonVariant::Secondary
        },
        can_drop,
        drop_hover,
        false,
    );

    let [ox, oy, ow, oh] = chrome.drop_one;
    let one_hover =
        can_drop && ore_ui::rect_contains_touch(ox, oy, ow, oh, cursor.0, cursor.1);
    ore_ui::button(
        batch,
        atlas,
        ox,
        oy,
        ow,
        oh,
        "Drop 1",
        ButtonVariant::Secondary,
        can_drop,
        one_hover,
        false,
    );
}

/// Hit-test the shared mobile Ore UI container chrome controls.
pub fn hit_mobile_chrome(chrome: &MobileChrome, cursor: (f32, f32)) -> Option<ChromeAction> {
    use horizon_client_render::ore_ui::rect_contains_touch;
    let [cx, cy, cw, ch] = chrome.close;
    if rect_contains_touch(cx, cy, cw, ch, cursor.0, cursor.1) {
        return Some(ChromeAction::Close);
    }
    let [qx, qy, qw, qh] = chrome.quick_move;
    if rect_contains_touch(qx, qy, qw, qh, cursor.0, cursor.1) {
        return Some(ChromeAction::ToggleQuickMove);
    }
    let [dx, dy, dw, dh] = chrome.drop_stack;
    if rect_contains_touch(dx, dy, dw, dh, cursor.0, cursor.1) {
        return Some(ChromeAction::DropStack);
    }
    let [ox, oy, ow, oh] = chrome.drop_one;
    if rect_contains_touch(ox, oy, ow, oh, cursor.0, cursor.1) {
        return Some(ChromeAction::DropOne);
    }
    None
}

/// Whether `(mx, my)` lies inside the outer mobile Ore UI panel (so taps on
/// the header/toolbar are not treated as `clicked_outside` item throws).
pub fn inside_mobile_chrome(chrome: &MobileChrome, mx: f64, my: f64) -> bool {
    let [px, py, pw, ph] = chrome.panel;
    horizon_client_render::ore_ui::rect_contains(px, py, pw, ph, mx as f32, my as f32)
}

/// Active long-press stack split state on mobile touch screens.
///
/// Holding a populated inventory slot fills an Ore UI Creeper-green bar above
/// the slot (`ore_ui::split_stack_bar`) and releases a proportional partial
/// stack into the carried cursor.
#[derive(Clone, Debug)]
pub struct SplitHold {
    pub slot: usize,
    pub stack_count: u32,
    pub started_at: std::time::Instant,
    pub origin: (f32, f32),
}

impl SplitHold {
    pub fn start(slot: usize, stack_count: u32, origin: (f32, f32)) -> Self {
        Self {
            slot,
            stack_count: stack_count.max(1),
            started_at: std::time::Instant::now(),
            origin,
        }
    }

    /// Fill fraction (`0.0..=1.0`), starting at one item's share so an instant
    /// lift after the hold haptic still picks up a meaningful split.
    pub fn progress(&self) -> f32 {
        let elapsed = self.started_at.elapsed().as_secs_f32();
        let min_frac = (1.0 / self.stack_count.max(1) as f32).clamp(0.05, 0.5);
        (min_frac + (1.0 - min_frac) * (elapsed / SPLIT_FILL_SECS)).clamp(min_frac, 1.0)
    }

    /// Proportional number of items to pick up on release (`1..=stack_count`).
    pub fn split_count(&self) -> u32 {
        ((self.stack_count as f32 * self.progress()).round() as u32).clamp(1, self.stack_count)
    }

    /// Whether the pointer drifted far enough away from the slot to cancel.
    pub fn moved_too_far(&self, cursor: (f32, f32)) -> bool {
        let dx = cursor.0 - self.origin.0;
        let dy = cursor.1 - self.origin.1;
        (dx * dx + dy * dy).sqrt() > 14.0
    }

    /// Draw the Ore UI green split-stack bar and numeric preview badge above
    /// the held slot at `(slot_x, slot_y)`.
    pub fn draw(
        &self,
        batch: &mut horizon_client_render::hud::HudBatch,
        atlas: &horizon_client_render::hud::HudAtlas,
        slot_x: f32,
        slot_y: f32,
    ) {
        use horizon_client_render::ore_ui;
        let progress = self.progress();
        let bar_w = 20.0;
        let bar_h = 5.0;
        let bar_x = (slot_x - 2.0).floor();
        let bar_y = (slot_y - bar_h - 2.0).floor();
        ore_ui::split_stack_bar(batch, atlas, bar_x, bar_y, bar_w, bar_h, progress);

        let label = format!("{}/{}", self.split_count(), self.stack_count);
        let tw = horizon_client_render::hud::HudBatch::text_width(atlas, &label);
        let bw = (tw + 6.0).ceil();
        let bh = 11.0;
        let bx = (slot_x + 8.0 - bw * 0.5)
            .clamp(2.0, (batch.width - bw - 2.0).max(2.0))
            .floor();
        let by = (bar_y - bh - 1.0).max(2.0).floor();
        ore_ui::fill_argb(batch, atlas, bx, by, bw, bh, ore_ui::BG_PANEL_DARK);
        ore_ui::border_1px(batch, atlas, bx, by, bw, bh, ore_ui::accent_bright());
        batch.text(
            atlas,
            &label,
            bx + 3.0,
            by + 2.0,
            ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INV: Image = Image {
        left: 100,
        top: 50,
        width: 176,
        height: 166,
    };

    #[test]
    fn window_edges() {
        assert!(!clicked_outside(100.0, 50.0, INV, None));
        assert!(clicked_outside(99.9, 60.0, INV, None));
        assert!(clicked_outside(276.0, 60.0, INV, None));
        assert!(!clicked_outside(275.9, 215.9, INV, None));
    }

    #[test]
    fn the_open_book_is_not_outside() {
        let book = Book {
            visible: true,
            selected_tab_hovered: false,
        };
        assert!(!clicked_outside(10.0, 100.0, INV, Some(book)));
        assert!(clicked_outside(-60.0, 100.0, INV, Some(book)));
        assert!(!clicked_outside(
            -60.0,
            100.0,
            INV,
            Some(Book {
                selected_tab_hovered: true,
                ..book
            })
        ));
        let closed = Book {
            visible: false,
            ..book
        };
        assert!(clicked_outside(10.0, 100.0, INV, Some(closed)));
    }

    #[test]
    fn a_carried_stack_thrown_outside() {
        let mut clicks = Clicks::default();
        let out = Target::<usize>::Outside;
        assert_eq!(clicks.press(&out, Button::Left, false, false, false), None);
        assert_eq!(
            clicks.release(&out, Button::Left, false, false, false, false),
            Release::Click(Input::Pickup)
        );
        // Shift never quick-moves outside, and an empty hand throws nothing.
        assert_eq!(
            clicks.press(&out, Button::Right, true, true, false),
            Some(Input::Throw)
        );
        assert_eq!(
            clicks.release(&out, Button::Right, true, false, true, false),
            Release::Nothing
        );
    }

    #[test]
    fn another_button_cancels_the_drag() {
        let mut clicks = Clicks::default();
        let slot = Target::Slot(3);
        clicks.press(&slot, Button::Left, false, false, false);
        assert_eq!(
            clicks.release(&slot, Button::Right, false, true, false, false),
            Release::Nothing
        );
        assert_eq!(
            clicks.release(&slot, Button::Left, false, true, false, false),
            Release::Nothing
        );
        assert_eq!(
            clicks.release(&slot, Button::Left, false, true, true, false),
            Release::Click(Input::QuickMove)
        );
    }

    /// A press whose release never arrives (the pointer left the window, or
    /// the screen closed first) leaves `isQuickCrafting` set; the next screen
    /// starts with its own state, as `AbstractContainerScreen` does, so the
    /// reset the game runs on open/close makes clicks work again.
    #[test]
    fn a_lost_release_does_not_wedge_the_next_screen() {
        let mut clicks = Clicks::default();
        let slot = Target::<usize>::Slot(3);
        // Pressed with a stack carried: a quick craft drag starts, and its
        // release is lost.
        assert_eq!(clicks.press(&slot, Button::Left, false, false, false), None);
        assert!(clicks.quick_crafting().is_some());
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            None,
            "the stuck drag swallows the next press"
        );
        // A new screen: fresh state, so the press is a normal click again.
        clicks = Clicks::default();
        assert!(clicks.quick_crafting().is_none());
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            Some(Input::Pickup)
        );
    }

    /// #1737: a press whose release never arrives (the pointer left the
    /// window) leaves `isQuickCrafting` set, and `press` answers `None` for
    /// every later press, so the Shift quick move and the clicks on the
    /// inventory go dead. The drag belongs to the screen that has it
    /// (`AbstractContainerScreen` holds `isQuickCrafting`), so the screen
    /// that takes the pointer over drops it and the quick move works again.
    #[test]
    fn a_lost_release_does_not_wedge_the_quick_move() {
        let mut clicks = Clicks::default();
        let slot = Target::<usize>::Slot(3);
        // Pressed with a stack carried: a quick craft drag starts, and its
        // release never arrives.
        assert_eq!(clicks.press(&slot, Button::Left, false, false, false), None);
        assert!(clicks.quick_crafting().is_some());
        // The stuck drag swallows the next press: the Shift quick move stops
        // working and the inventory stops answering.
        assert_eq!(clicks.press(&slot, Button::Right, true, true, false), None);
        // The screen that takes the pointer over starts with its own state.
        clicks.cancel_drag();
        assert!(clicks.quick_crafting().is_none());
        // The quick move works again.
        assert_eq!(
            clicks.press(&slot, Button::Right, true, true, false),
            Some(Input::QuickMove)
        );
        assert_eq!(
            clicks.press(&slot, Button::Left, true, false, false),
            Some(Input::Pickup)
        );
    }
}
