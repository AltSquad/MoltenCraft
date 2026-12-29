//! Capability `ui`'s panel beside container screens (WIT `interface
//! browser`, docs/mods.md): the items a recipe viewer mod lists, drawn as
//! crisp Bedrock Ore UI item slots in pages right of the screen's window,
//! with an IME-safe search box under them. The mod says what the panel holds;
//! the game pages it and tells the mod what the player clicked, typed, and
//! which of the mod's keys went down over an item. With no mod showing a
//! panel, each hook here returns after one check.
use super::Game;
#[cfg(feature = "mods")]
use {
    super::Screen,
    horizon_client::{hud::HudBatch, items::ItemStack, ore_ui, ui::EditBox},
    horizon_mods::{BrowserClick, BrowserEvent, BrowserStack},
};

#[cfg(not(feature = "mods"))]
impl Game<'_> {
    pub(super) fn draw_mod_browser(&mut self, _batch: &mut horizon_client::hud::HudBatch) {}
    pub(super) fn mod_browser_press(&mut self, _right: bool) -> bool {
        false
    }
    pub(super) fn mod_browser_typing(&self) -> bool {
        false
    }
    pub(super) fn mod_browser_key(&mut self, _event: &winit::event::KeyEvent) {}
    pub(super) fn mod_browser_text(&mut self, _text: Option<&str>, _backspace: bool) {}
    pub(super) fn mod_browser_closed(&mut self) {}
}

/// One slot of the panel, in GUI pixels.
#[cfg(feature = "mods")]
const SLOT: f32 = 18.0;
/// The most columns the panel takes, and the fewest it shows with.
#[cfg(feature = "mods")]
const COLUMNS: (usize, usize) = (12, 2);
/// The gap between the window and the panel, and the screen's edges.
#[cfg(feature = "mods")]
const MARGIN: f32 = 8.0;
/// Search bar height (Ore UI recessed input box).
#[cfg(feature = "mods")]
const SEARCH_H: f32 = 18.0;

/// The panel's state in the game.
#[cfg(feature = "mods")]
#[derive(Default)]
pub(super) struct Browser {
    /// The items' owner and version they were made from.
    of: Option<(usize, u64)>,
    /// The mod's items as stacks; `None` for an item the game doesn't have.
    stacks: Vec<Option<ItemStack>>,
    page: usize,
    search: Option<EditBox>,
    /// The search text the mod last heard.
    sent: String,
    /// `set-recipes`' recipes, shown instead of the items.
    pub(super) recipes: Option<super::mod_browser_recipes::Pages>,
}

/// Where the panel's parts are this frame.
#[cfg(feature = "mods")]
pub(super) struct Layout {
    /// The panel's whole area, for clicks that hit none of its parts.
    pub(super) area: [f32; 4],
    /// The grid's top left corner, its columns and rows.
    pub(super) grid: (f32, f32),
    pub(super) columns: usize,
    pub(super) rows: usize,
    /// The page arrows' row.
    pub(super) arrows_y: f32,
    pub(super) search: [f32; 4],
}
#[cfg(feature = "mods")]
impl Layout {
    fn per_page(&self) -> usize {
        self.columns * self.rows
    }
    pub(super) fn width(&self) -> f32 {
        self.columns as f32 * SLOT
    }
    fn slot(&self, n: usize) -> (f32, f32) {
        (
            self.grid.0 + (n % self.columns) as f32 * SLOT,
            self.grid.1 + (n / self.columns) as f32 * SLOT,
        )
    }
    /// The page arrows: backward, then forward.
    pub(super) fn arrows(&self) -> [(f32, f32); 2] {
        [
            (self.grid.0, self.arrows_y),
            (self.grid.0 + self.width() - 12.0, self.arrows_y),
        ]
    }
}

#[cfg(feature = "mods")]
pub(super) fn inside(p: (f32, f32), [x, y, w, h]: [f32; 4]) -> bool {
    ore_ui::rect_contains(x, y, w, h, p.0, p.1)
}

#[cfg(feature = "mods")]
impl Game<'_> {
    fn browser_batch(&self) -> Option<HudBatch> {
        let r = self.renderer.as_ref()?;
        Some(HudBatch::new([r.config.width, r.config.height]))
    }

    /// The mod showing a panel, with its items made into stacks once per
    /// `set-items`; none while no mod shows one or no container screen is up.
    fn browser_sync(&mut self) -> Option<usize> {
        if self.screen != Screen::Inventory || self.title.is_some() {
            return None;
        }
        let Some((owner, version)) = self.mods.mods.browser_items().map(|(o, v, _)| (o, v)) else {
            self.mods.browser.of = None;
            self.mods.browser.stacks.clear();
            return None;
        };
        if self.mods.browser.of != Some((owner, version)) {
            let items = self.res.items();
            let stacks = self
                .mods
                .mods
                .browser_items()
                .map_or_else(Vec::new, |(_, _, list)| {
                    list.iter().map(|s| browser_stack(items, s)).collect()
                });
            self.mods.browser.stacks = stacks;
            // The same title again (the mod updating its buttons) keeps the page.
            let old = self.mods.browser.recipes.take();
            self.mods.browser.recipes = self
                .mods
                .mods
                .browser_recipes(owner)
                .map(|shown| super::mod_browser_recipes::Pages::new(items, shown, old));
            self.mods.browser.of = Some((owner, version));
        }
        Some(owner)
    }

    /// The panel's parts: right of the container window, respecting safe-area
    /// insets and lifting the search bar cleanly above the soft keyboard (IME)
    /// when active. None when the screen has no room for it.
    fn browser_layout(&self, batch: &HudBatch) -> Option<Layout> {
        let insets = ore_ui::safe_insets_gui(batch.scale);
        let image = self.container_image(batch);
        let panel_left = ((image.left + image.width) as f32 + MARGIN).max(insets.left + MARGIN);
        let panel_right = batch.width - insets.right - MARGIN;
        let inner_left = panel_left + 4.0;
        let inner_right = panel_right - 4.0;
        let columns = (((inner_right - inner_left) / SLOT).floor().max(0.0) as usize)
            .min(COLUMNS.0);
        if columns < COLUMNS.1 {
            return None;
        }
        let grid_w = columns as f32 * SLOT;
        let x = (inner_left + (inner_right - inner_left - grid_w) * 0.5).floor();

        let panel_top = insets.top + MARGIN;
        let arrows_y = panel_top + 4.0;
        let top = arrows_y + 17.0 + 4.0;
        let raw_search_bottom = batch.height - insets.bottom - MARGIN - 4.0;
        let natural_rows =
            ((raw_search_bottom - SEARCH_H - 4.0 - top) / SLOT).floor().max(0.0) as usize;
        if natural_rows == 0 {
            return None;
        }

        // Lift the search box cleanly above the active soft keyboard.
        let ime_lift = ore_ui::ime_lift_y(raw_search_bottom, batch.height, batch.scale);
        let search_y = (raw_search_bottom - ime_lift - SEARCH_H)
            .max(panel_top + 4.0)
            .floor();
        let search = [x, search_y, grid_w, SEARCH_H];
        let rows = ((search_y - 4.0 - top) / SLOT).floor().max(0.0) as usize;
        let panel_bottom = (search_y + SEARCH_H + 4.0).min(batch.height - insets.bottom);
        let panel_h = (panel_bottom - panel_top).max(SEARCH_H + 8.0);

        Some(Layout {
            area: [panel_left, panel_top, (panel_right - panel_left).max(0.0), panel_h],
            grid: (x, top),
            columns,
            rows,
            arrows_y,
            search,
        })
    }

    fn browser_pages(&self, layout: &Layout) -> usize {
        let per = layout.per_page();
        if per == 0 {
            return 1;
        }
        self.mods.browser.stacks.len().div_ceil(per).max(1)
    }

    /// The stack under the pointer on the panel, an item's or a recipe's,
    /// as the mod sent it and as a stack.
    fn browser_pointed_stack(&self, layout: &Layout) -> Option<(BrowserStack, ItemStack)> {
        if layout.rows == 0 {
            return None;
        }
        if self.mods.browser.recipes.is_some() {
            if let Some((_, sent, stack)) = self.recipe_tab_hovered(layout) {
                return Some((sent, stack));
            }
            let (_, _, sent, stack) = self.recipe_slot_hovered(layout)?;
            return Some((sent, stack));
        }
        let (index, stack) = self.browser_hovered(layout)?;
        let (_, _, items) = self.mods.mods.browser_items()?;
        Some((items.get(index)?.clone(), stack))
    }

    /// The panel's item under the pointer: its index and stack.
    fn browser_hovered(&self, layout: &Layout) -> Option<(usize, ItemStack)> {
        if self.mods.browser.recipes.is_some() || layout.per_page() == 0 {
            return None;
        }
        let first = self.mods.browser.page * layout.per_page();
        (0..layout.per_page()).find_map(|n| {
            let (x, y) = layout.slot(n);
            if !inside(self.cursor, [x, y, SLOT, SLOT]) {
                return None;
            }
            let stack = self.mods.browser.stacks.get(first + n)?.clone()?;
            Some((first + n, stack))
        })
    }

    fn browser_search(&mut self, layout: &Layout) -> &mut EditBox {
        let search = self.mods.browser.search.get_or_insert_with(|| {
            let mut edit = EditBox::new(0.0, 0.0, 0.0, 0.0);
            edit.max_length = 50;
            edit.focused = false;
            edit
        });
        [search.x, search.y, search.width, search.height] = layout.search;
        search
    }

    /// The items' page navigation and Ore UI slot grid.
    fn draw_browser_items(&mut self, batch: &mut HudBatch, layout: &Layout) {
        let pages = self.browser_pages(layout);
        self.mods.browser.page = self.mods.browser.page.min(pages - 1);
        let page = self.mods.browser.page;
        let cursor = self.cursor;
        if layout.rows == 0 {
            return;
        }

        if pages > 1 {
            let labels = [
                self.translate("gui.recipebook.previous_page", "Previous Page"),
                self.translate("gui.recipebook.next_page", "Next Page"),
            ];
            let shown = [page > 0, page + 1 < pages];
            let atlas = &self.gui.atlas;
            for (((x, y), glyph), (label, shown)) in layout
                .arrows()
                .into_iter()
                .zip(["<", ">"])
                .zip(labels.iter().zip(shown))
            {
                if !shown {
                    continue;
                }
                let hover = ore_ui::rect_contains_touch(x, y, 12.0, 17.0, cursor.0, cursor.1);
                ore_ui::icon_button_glyph(
                    batch,
                    atlas,
                    x,
                    y,
                    12.0,
                    17.0,
                    glyph,
                    label,
                    ore_ui::ButtonVariant::Secondary,
                    true,
                    hover,
                    false,
                );
            }
            let text = format!("{}/{pages}", page + 1);
            let w = HudBatch::text_width(atlas, &text);
            let x = (layout.grid.0 + (layout.width() - w) / 2.0).floor();
            batch.text(
                atlas,
                &text,
                x,
                layout.arrows_y + 5.0,
                ore_ui::color(ore_ui::TEXT_PRIMARY),
                true,
            );
        }

        // Recessed Ore UI grid well.
        ore_ui::inset_well(
            batch,
            &self.gui.atlas,
            layout.grid.0 - 2.0,
            layout.grid.1 - 2.0,
            layout.width() + 4.0,
            layout.rows as f32 * SLOT + 4.0,
        );

        let first = page * layout.per_page();
        for n in 0..layout.per_page() {
            let Some(stack) = self.mods.browser.stacks.get(first + n) else {
                break;
            };
            let Some(stack) = stack.clone() else {
                continue;
            };
            let (x, y) = layout.slot(n);
            {
                let atlas = &self.gui.atlas;
                ore_ui::fill_argb(
                    batch,
                    atlas,
                    x + 1.0,
                    y + 1.0,
                    16.0,
                    16.0,
                    ore_ui::BG_PANEL_DARK,
                );
                ore_ui::border_1px(batch, atlas, x, y, SLOT, SLOT, ore_ui::BORDER_OUTER);
            }
            self.draw_item(batch, &stack, x + 1.0, y + 1.0);
            let rect = [x + 1.0, y + 1.0, 16.0, 16.0];
            if inside(cursor, [x, y, SLOT, SLOT]) {
                let atlas = &self.gui.atlas;
                ore_ui::fill_argb(
                    batch,
                    atlas,
                    x + 1.0,
                    y + 1.0,
                    16.0,
                    16.0,
                    ore_ui::with_alpha(ore_ui::BTN_SECONDARY_ACTIVE, 0x80),
                );
                ore_ui::border_1px(
                    batch,
                    atlas,
                    x,
                    y,
                    SLOT,
                    SLOT,
                    ore_ui::ACCENT_GREEN_BRIGHT,
                );
            }
            let name = self.pack.names.display_item(&stack.item);
            horizon_client::widgets::record_as(
                &name,
                rect,
                true,
                horizon_client::widgets::Kind::Button,
            );
        }
    }

    /// Draws the Ore UI panel over the open container screen, then the carried
    /// stack or the tooltip again so they stay on top of it.
    pub(super) fn draw_mod_browser(&mut self, batch: &mut HudBatch) {
        if self.browser_sync().is_none() {
            return;
        }
        let Some(layout) = self.browser_layout(batch) else {
            return;
        };
        let cursor = self.cursor;
        ore_ui::panel(
            batch,
            &self.gui.atlas,
            layout.area[0],
            layout.area[1],
            layout.area[2],
            layout.area[3],
            true,
        );
        if self.mods.browser.recipes.is_some() {
            if layout.rows > 0 {
                self.draw_browser_recipes(batch, &layout);
            }
        } else {
            self.draw_browser_items(batch, &layout);
        }
        let hint = self.translate("gui.recipebook.search_hint", "Search...");
        let search = self.browser_search(&layout);
        // The hint shows in an empty box without focus, as the recipe book's.
        search.suggestion = (search.value.is_empty() && !search.focused).then_some(hint);
        let mut search = search.clone();
        search.draw(batch, &self.gui.atlas, None);
        self.mods.browser.search = Some(search);
        if self.carried.is_some() {
            self.draw_carried(batch);
        } else if let Some(stack) = self.browser_pointed_stack(&layout) {
            let lines = self.stack_tooltip(&stack.1);
            self.draw_tooltip_lines(batch, &lines, cursor.0, cursor.1);
        } else {
            self.draw_slot_tooltip(batch);
        }
    }

    /// A mouse press on a container screen: true when the panel took it
    /// (its search box, page arrows, items or empty space; a click there
    /// never throws the carried stack).
    pub(super) fn mod_browser_press(&mut self, right: bool) -> bool {
        let Some(owner) = self.browser_sync() else {
            return false;
        };
        let Some(batch) = self.browser_batch() else {
            return false;
        };
        let Some(layout) = self.browser_layout(&batch) else {
            return false;
        };
        let cursor = self.cursor;
        let shift = self.has_shift_down();
        let atlas = &self.gui.atlas;
        let search = self.mods.browser.search.get_or_insert_with(|| {
            let mut edit = EditBox::new(0.0, 0.0, 0.0, 0.0);
            edit.max_length = 50;
            edit
        });
        [search.x, search.y, search.width, search.height] = layout.search;
        if ore_ui::rect_contains_touch(
            layout.search[0],
            layout.search[1],
            layout.search[2],
            layout.search[3],
            cursor.0,
            cursor.1,
        ) {
            search.focused = true;
            search.click(atlas, cursor.0, shift, false);
            search.reset_blink();
            return true;
        }
        search.focused = false;
        if layout.rows == 0 {
            return inside(cursor, layout.area);
        }
        if self.mods.browser.recipes.is_some() {
            return self.browser_recipes_press(&layout, owner, right)
                || inside(cursor, layout.area);
        }
        let pages = self.browser_pages(&layout);
        let page = self.mods.browser.page;
        let [back, forward] = layout.arrows();
        let step = if pages > 1
            && page > 0
            && ore_ui::rect_contains_touch(back.0, back.1, 12.0, 17.0, cursor.0, cursor.1)
        {
            Some(page - 1)
        } else if pages > 1
            && page + 1 < pages
            && ore_ui::rect_contains_touch(forward.0, forward.1, 12.0, 17.0, cursor.0, cursor.1)
        {
            Some(page + 1)
        } else {
            None
        };
        if let Some(to) = step {
            self.mods.browser.page = to;
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            return true;
        }
        if let Some((index, _)) = self.browser_hovered(&layout) {
            let event = BrowserEvent::Clicked(BrowserClick {
                index: index as u32,
                right,
            });
            self.mods.mods.browser_event(owner, event);
            return true;
        }
        inside(cursor, layout.area)
    }

    /// Whether keys go to the panel's search box.
    pub(super) fn mod_browser_typing(&self) -> bool {
        self.screen == Screen::Inventory
            && self.mods.browser.of.is_some()
            && self.mods.browser.search.as_ref().is_some_and(|s| s.focused)
    }

    /// A key press while the search box has focus.
    pub(super) fn mod_browser_key(&mut self, event: &winit::event::KeyEvent) {
        use winit::keyboard::PhysicalKey;
        let shortcut = self.edit_shortcut(event);
        let ctrl = self.has_control_down();
        let shift = self.has_shift_down();
        let Some(search) = self.mods.browser.search.as_mut() else {
            return;
        };
        if let Some(shortcut) = shortcut {
            search.shortcut(shortcut, &mut self.clipboard);
        } else {
            let handled = match event.physical_key {
                PhysicalKey::Code(code) => search.key(code, ctrl, shift),
                _ => false,
            };
            if !handled
                && !ctrl
                && let Some(text) = &event.text
            {
                let text: String = text.chars().filter(|c| !c.is_control()).collect();
                search.insert_text(&text);
            }
        }
        search.reset_blink();
        self.browser_searched();
    }

    /// Text typed (or one backspace) into the search box (`horizon-ctl type`).
    pub(super) fn mod_browser_text(&mut self, text: Option<&str>, backspace: bool) {
        let Some(search) = self.mods.browser.search.as_mut() else {
            return;
        };
        if backspace {
            search.delete_chars(-1);
        } else if let Some(text) = text {
            search.insert_text(text);
        }
        self.browser_searched();
    }

    /// The mod hears the search text when it changed.
    fn browser_searched(&mut self) {
        let (Some((owner, _)), Some(search)) = (self.mods.browser.of, &self.mods.browser.search)
        else {
            return;
        };
        if search.value != self.mods.browser.sent {
            let value = search.value.clone();
            self.mods.browser.sent.clone_from(&value);
            self.mods.browser.page = 0;
            self.mods
                .mods
                .browser_event(owner, BrowserEvent::Search(value));
        }
    }

    /// The container screen closed: the search box lets go of the keys.
    pub(super) fn mod_browser_closed(&mut self) {
        if let Some(search) = self.mods.browser.search.as_mut() {
            search.focused = false;
        }
    }

    /// The item under the pointer on a container screen, for the mods' keys
    /// (`browser`'s `key` event): the panel's, else a slot's.
    pub(super) fn mod_browser_pointed(&mut self) -> Option<BrowserStack> {
        let batch = self.browser_batch()?;
        let stack = match self
            .browser_sync()
            .and_then(|_| self.browser_layout(&batch))
        {
            // The panel's stacks as the mod sent them.
            Some(layout) if inside(self.cursor, layout.area) => {
                return Some(self.browser_pointed_stack(&layout)?.0);
            }
            _ => {
                let slot = self.slot_at(&batch, self.cursor.0, self.cursor.1)?;
                self.slot_view(slot)?
            }
        };
        Some(BrowserStack {
            item: stack.item.to_string(),
            count: stack.count,
            components: super::mod_recipes::components(&stack),
        })
    }
}

/// A mod's item as a stack: an item the game has, its components read as
/// `/give` reads them (ones it can't read are left out).
#[cfg(feature = "mods")]
pub(super) fn browser_stack(
    items: &horizon_client::items::Items,
    s: &BrowserStack,
) -> Option<ItemStack> {
    items.get(&s.item)?;
    let (damage, extra) = if s.components.is_empty() {
        (0, None)
    } else {
        horizon_client::item_data::command_components(&s.components).map_or((0, None), |tag| {
            horizon_client::item_data::decode_components(Some(&tag))
        })
    };
    Some(ItemStack {
        item: s.item.as_str().into(),
        count: s.count.clamp(1, 99),
        damage,
        extra,
    })
}
