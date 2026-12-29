//! The Statistics screen (`StatsScreen`): General, Items and Mobs tabs over
//! the player's statistics, styled with Bedrock Ore UI primitives and safe-area
//! insets.
use super::{Game, Screen};
use horizon_client::{hud::HudBatch, items::ItemStack, ore_ui, text::Text, ui};
use std::fmt::Write as _;

/// `Stats.CUSTOM` in registration order with its formatter.
const CUSTOM: &[(&str, Format)] = &[
    ("leave_game", Format::Default),
    ("play_time", Format::Time),
    ("total_world_time", Format::Time),
    ("time_since_death", Format::Time),
    ("time_since_rest", Format::Time),
    ("sneak_time", Format::Time),
    ("walk_one_cm", Format::Distance),
    ("crouch_one_cm", Format::Distance),
    ("sprint_one_cm", Format::Distance),
    ("walk_on_water_one_cm", Format::Distance),
    ("fall_one_cm", Format::Distance),
    ("climb_one_cm", Format::Distance),
    ("fly_one_cm", Format::Distance),
    ("walk_under_water_one_cm", Format::Distance),
    ("minecart_one_cm", Format::Distance),
    ("boat_one_cm", Format::Distance),
    ("pig_one_cm", Format::Distance),
    ("happy_ghast_one_cm", Format::Distance),
    ("horse_one_cm", Format::Distance),
    ("aviate_one_cm", Format::Distance),
    ("swim_one_cm", Format::Distance),
    ("strider_one_cm", Format::Distance),
    ("nautilus_one_cm", Format::Distance),
    ("jump", Format::Default),
    ("drop", Format::Default),
    ("damage_dealt", Format::Tenths),
    ("damage_dealt_absorbed", Format::Tenths),
    ("damage_dealt_resisted", Format::Tenths),
    ("damage_taken", Format::Tenths),
    ("damage_blocked_by_shield", Format::Tenths),
    ("damage_absorbed", Format::Tenths),
    ("damage_resisted", Format::Tenths),
    ("deaths", Format::Default),
    ("mob_kills", Format::Default),
    ("animals_bred", Format::Default),
    ("player_kills", Format::Default),
    ("fish_caught", Format::Default),
    ("talked_to_villager", Format::Default),
    ("traded_with_villager", Format::Default),
    ("eat_cake_slice", Format::Default),
    ("fill_cauldron", Format::Default),
    ("use_cauldron", Format::Default),
    ("clean_armor", Format::Default),
    ("clean_banner", Format::Default),
    ("clean_shulker_box", Format::Default),
    ("interact_with_brewingstand", Format::Default),
    ("interact_with_beacon", Format::Default),
    ("inspect_dropper", Format::Default),
    ("inspect_hopper", Format::Default),
    ("inspect_dispenser", Format::Default),
    ("play_noteblock", Format::Default),
    ("tune_noteblock", Format::Default),
    ("pot_flower", Format::Default),
    ("trigger_trapped_chest", Format::Default),
    ("open_enderchest", Format::Default),
    ("enchant_item", Format::Default),
    ("play_record", Format::Default),
    ("interact_with_furnace", Format::Default),
    ("interact_with_crafting_table", Format::Default),
    ("open_chest", Format::Default),
    ("sleep_in_bed", Format::Default),
    ("sleep_in_straw_bed", Format::Default),
    ("open_shulker_box", Format::Default),
    ("open_barrel", Format::Default),
    ("interact_with_blast_furnace", Format::Default),
    ("interact_with_smoker", Format::Default),
    ("interact_with_lectern", Format::Default),
    ("interact_with_campfire", Format::Default),
    ("interact_with_cartography_table", Format::Default),
    ("interact_with_loom", Format::Default),
    ("interact_with_stonecutter", Format::Default),
    ("bell_ring", Format::Default),
    ("raid_trigger", Format::Default),
    ("raid_win", Format::Default),
    ("interact_with_anvil", Format::Default),
    ("interact_with_grindstone", Format::Default),
    ("target_hit", Format::Default),
    ("interact_with_smithing_table", Format::Default),
];

#[derive(Clone, Copy)]
enum Format {
    Default,
    Tenths,
    Distance,
    Time,
}

fn two(v: f64) -> String {
    format!("{v:.2}")
}

/// `StatFormatter`.
fn format(f: Format, v: i32) -> String {
    match f {
        Format::Default => {
            // NumberFormat.getIntegerInstance(Locale.US): thousands separators.
            let digits = v.unsigned_abs().to_string();
            let mut out = String::new();
            for (i, c) in digits.chars().enumerate() {
                if i > 0 && (digits.len() - i).is_multiple_of(3) {
                    out.push(',');
                }
                out.push(c);
            }
            if v < 0 {
                out.insert(0, '-');
            }
            out
        }
        Format::Tenths => two(f64::from(v) * 0.1),
        Format::Distance => {
            let m = f64::from(v) / 100.0;
            let km = m / 1000.0;
            if km > 0.5 {
                format!("{} km", two(km))
            } else if m > 0.5 {
                format!("{} m", two(m))
            } else {
                format!("{v} cm")
            }
        }
        Format::Time => {
            let s = f64::from(v) / 20.0;
            let (min, h) = (s / 60.0, s / 3600.0);
            let (d, y) = (h / 24.0, h / 24.0 / 365.0);
            if y > 0.5 {
                format!("{} y", two(y))
            } else if d > 0.5 {
                format!("{} d", two(d))
            } else if h > 0.5 {
                format!("{} h", two(h))
            } else if min > 0.5 {
                format!("{} min", two(min))
            } else {
                // Java's double + " s".
                let mut t = String::new();
                let _ = write!(t, "{s:?}");
                format!("{t} s")
            }
        }
    }
}

/// The item columns: (stat type, header sprite).
const COLUMNS: [(&str, &str); 6] = [
    ("mined", "gui/sprites/statistics/block_mined"),
    ("broken", "gui/sprites/statistics/item_broken"),
    ("crafted", "gui/sprites/statistics/item_crafted"),
    ("used", "gui/sprites/statistics/item_used"),
    ("picked_up", "gui/sprites/statistics/item_picked_up"),
    ("dropped", "gui/sprites/statistics/item_dropped"),
];

#[derive(Default)]
pub(super) struct StatsUi {
    tab: usize,
    /// The list's scrolling: the wheel and the held scrollbar.
    scroll: ui::Scroll,
    sort: Option<(usize, i32)>,
    /// Last rendered GUI scale so scroll/drag use matching safe insets.
    scale: f32,
}

/// Shared Ore UI screen geometry so drawing, clicking and scrolling always match.
struct StatsLayout {
    panel: [f32; 4],
    header: [f32; 4],
    close: [f32; 4],
    tabs: [f32; 4],
    well: [f32; 4],
    done: [f32; 4],
    list_x: f32,
    row_w: f32,
    top: f32,
    bottom: f32,
    scrollbar_x: f32,
    scrollbar_w: f32,
}

impl StatsLayout {
    fn new(w: f32, h: f32, scale: f32) -> Self {
        let mobile = ore_ui::mobile_ui_active();
        let insets = if mobile {
            ore_ui::safe_insets_gui(scale.max(1.0))
        } else {
            ore_ui::SafeInsets::default()
        };
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let (panel_w, panel_h) = if mobile {
            let margin = 6.0;
            (
                (sw - margin * 2.0).clamp(240.0, 420.0).min(sw).floor(),
                (sh - margin * 2.0).max(150.0).floor(),
            )
        } else {
            let margin = 12.0;
            (
                (sw - margin * 2.0).clamp(312.0, 380.0).min(sw).floor(),
                (sh - margin * 2.0).clamp(180.0, 340.0).min(sh).floor(),
            )
        };
        let panel_x = (sx + (sw - panel_w) * 0.5).floor();
        let panel_y = (sy + (sh - panel_h) * 0.5).floor();

        let header_h = 24.0;
        let header = [panel_x + 2.0, panel_y + 2.0, (panel_w - 4.0).max(0.0), header_h];
        let close_size = 20.0;
        let close = [
            panel_x + panel_w - 4.0 - close_size,
            panel_y + 4.0,
            close_size,
            close_size,
        ];
        let tabs = [
            panel_x + 2.0,
            header[1] + header_h,
            (panel_w - 4.0).max(0.0),
            22.0,
        ];

        let done_w = 160.0f32.min((panel_w - 20.0).max(60.0)).floor();
        let done = [
            (panel_x + (panel_w - done_w) * 0.5).floor(),
            panel_y + panel_h - 24.0,
            done_w,
            20.0,
        ];

        let well_x = panel_x + 6.0;
        let well_y = tabs[1] + tabs[3] + 4.0;
        let well_w = (panel_w - 12.0).max(40.0);
        let well_h = (done[1] - 4.0 - well_y).max(40.0);
        let well = [well_x, well_y, well_w, well_h];

        let scrollbar_w = if mobile { 8.0 } else { 6.0 };
        let scrollbar_x = well_x + well_w - 4.0 - scrollbar_w;
        let list_x = well_x + 4.0;
        let row_w = (scrollbar_x - list_x - 4.0).max(40.0);
        let top = well_y + 4.0;
        let bottom = well_y + well_h - 4.0;

        Self {
            panel: [panel_x, panel_y, panel_w, panel_h],
            header,
            close,
            tabs,
            well,
            done,
            list_x,
            row_w,
            top,
            bottom,
            scrollbar_x,
            scrollbar_w,
        }
    }

    /// Right-aligned column anchor for the 6 item stat columns.
    fn item_col_right(&self, col: usize) -> f32 {
        let usable = (self.row_w - 30.0).max(120.0);
        let step = (usable / COLUMNS.len() as f32).floor();
        self.list_x + 28.0 + step * (col + 1) as f32 - 2.0
    }
}

impl Game<'_> {
    pub(super) fn open_stats(&mut self) {
        self.load_stats();
        // StatsScreen.init: a server's client asks for its statistics.
        if self.remote.is_some() {
            self.send(horizon_protocol::packets::play::Serverbound::ClientCommand(
                horizon_protocol::packets::play::ClientCommand { action: 1 },
            ));
        }
        self.stats_ui = StatsUi {
            scale: 1.0,
            ..StatsUi::default()
        };
        self.screen = Screen::Stats;
    }

    fn stats_content(&self) -> f32 {
        let (row_h, rows) = self.stats_rows();
        row_h * rows as f32 + 4.0
    }

    fn stats_rows(&self) -> (f32, usize) {
        match self.stats_ui.tab {
            0 => (18.0, CUSTOM.len()),
            1 => {
                let n = self.stat_items().len();
                (24.0, if n == 0 { 0 } else { n + 1 })
            }
            _ => (38.0, self.stat_mobs().len()),
        }
    }

    /// Items (and block items) with any non-zero column.
    fn stat_items(&self) -> Vec<String> {
        let mut items: Vec<String> = Vec::new();
        for (ty, _) in COLUMNS {
            if let Some(m) = self.stats.values.get(&format!("minecraft:{ty}")) {
                for (k, v) in m {
                    if *v > 0 && k != "minecraft:air" && !items.contains(k) {
                        items.push(k.clone());
                    }
                }
            }
        }
        if let Some((col, order)) = self.stats_ui.sort {
            let ty = COLUMNS[col].0;
            items.sort_by_key(|i| self.stats.get(ty, i) * -order);
        }
        items
    }

    fn stat_mobs(&self) -> Vec<String> {
        let mut mobs: Vec<String> = Vec::new();
        for ty in ["killed", "killed_by"] {
            if let Some(m) = self.stats.values.get(&format!("minecraft:{ty}")) {
                for (k, v) in m {
                    if *v > 0 && !mobs.contains(k) {
                        mobs.push(k.clone());
                    }
                }
            }
        }
        mobs
    }

    pub(super) fn draw_stats(&mut self, batch: &mut HudBatch) {
        let (w, h, scale) = (batch.width, batch.height, batch.scale);
        self.stats_ui.scale = scale.max(1.0);
        let layout = StatsLayout::new(w, h, scale);
        let cursor = self.cursor;

        // Backdrop, outer panel, header bar, close button, tabs, and inset well.
        {
            let atlas = &self.gui.atlas;
            ore_ui::screen_backdrop(batch, atlas, true);
            ore_ui::panel(
                batch,
                atlas,
                layout.panel[0],
                layout.panel[1],
                layout.panel[2],
                layout.panel[3],
                true,
            );
            ore_ui::header_bar_text(
                batch,
                atlas,
                layout.header[0],
                layout.header[1],
                layout.header[2],
                layout.header[3],
                &Text::translate("gui.stats", &[]),
                false,
            );
            let close_hover = ore_ui::rect_contains_touch(
                layout.close[0],
                layout.close[1],
                layout.close[2],
                layout.close[3],
                cursor.0,
                cursor.1,
            );
            ore_ui::close_button(
                batch,
                atlas,
                layout.close[0],
                layout.close[1],
                layout.close[2],
                close_hover,
                false,
            );

            let tab_owned: [String; 3] = [
                Text::translate("stat.generalButton", &[]).plain(),
                Text::translate("stat.itemsButton", &[]).plain(),
                Text::translate("stat.mobsButton", &[]).plain(),
            ];
            let tab_labels = [
                tab_owned[0].as_str(),
                tab_owned[1].as_str(),
                tab_owned[2].as_str(),
            ];
            let hovered_tab = ore_ui::tab_strip_hit(
                layout.tabs[0],
                layout.tabs[1],
                layout.tabs[2],
                layout.tabs[3],
                3,
                cursor.0,
                cursor.1,
            );
            ore_ui::tab_strip(
                batch,
                atlas,
                layout.tabs[0],
                layout.tabs[1],
                layout.tabs[2],
                layout.tabs[3],
                &tab_labels,
                self.stats_ui.tab,
                hovered_tab,
            );

            ore_ui::inset_well(
                batch,
                atlas,
                layout.well[0],
                layout.well[1],
                layout.well[2],
                layout.well[3],
            );
        }

        // Scrollable content clipped inside the inset well.
        let (row_h, rows) = self.stats_rows();
        let content = row_h * rows as f32 + 4.0;
        self.stats_ui.scroll.clamp(layout.top, layout.bottom, content);
        let scroll = self.stats_ui.scroll.amount;
        let row_y = |i: usize| layout.top + 2.0 + i as f32 * row_h - scroll;
        let intersects = |y: f32| y + row_h > layout.top && y < layout.bottom;
        let clip_start = batch.vertices.len();

        match self.stats_ui.tab {
            0 => {
                let atlas = &self.gui.atlas;
                let mut sorted: Vec<(Text, String)> = CUSTOM
                    .iter()
                    .map(|(k, f)| {
                        let label = Text::translate(&format!("stat.minecraft.{k}"), &[]);
                        let v = self.stats.get("custom", &format!("minecraft:{k}"));
                        (label, format(*f, v))
                    })
                    .collect();
                sorted.sort_by_key(|(l, _)| l.plain());
                for (i, (label, value)) in sorted.iter().enumerate() {
                    let y = row_y(i);
                    if !intersects(y) {
                        continue;
                    }
                    let hovered = ore_ui::rect_contains(
                        layout.list_x,
                        y,
                        layout.row_w,
                        row_h - 1.0,
                        cursor.0,
                        cursor.1,
                    );
                    let row_bg = if hovered {
                        ore_ui::BTN_SECONDARY_ACTIVE
                    } else if i % 2 == 0 {
                        ore_ui::BG_PANEL
                    } else {
                        ore_ui::BG_PANEL_ELEVATED
                    };
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        layout.list_x,
                        y,
                        layout.row_w,
                        row_h - 1.0,
                        row_bg,
                    );
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        layout.list_x,
                        y + row_h - 1.0,
                        layout.row_w,
                        1.0,
                        ore_ui::BORDER_OUTER,
                    );
                    let ty = (y + (row_h - 8.0) * 0.5).floor();
                    batch.text_styled(
                        atlas,
                        label,
                        layout.list_x + 6.0,
                        ty,
                        ore_ui::color(ore_ui::TEXT_PRIMARY),
                        true,
                    );
                    let vw = HudBatch::text_width(atlas, value);
                    batch.text(
                        atlas,
                        value,
                        layout.list_x + layout.row_w - vw - 6.0,
                        ty,
                        ore_ui::color(ore_ui::TEXT_SECONDARY),
                        true,
                    );
                }
            }
            1 => {
                let items = self.stat_items();
                if items.is_empty() {
                    let atlas = &self.gui.atlas;
                    let msg = Text::literal("No item statistics yet");
                    let mw = atlas.font.width_text(&msg);
                    batch.text_styled(
                        atlas,
                        &msg,
                        (layout.list_x + (layout.row_w - mw) * 0.5).floor(),
                        (layout.top + (layout.bottom - layout.top - 8.0) * 0.5).floor(),
                        ore_ui::color(ore_ui::TEXT_MUTED),
                        true,
                    );
                } else {
                    // Header row of Ore UI sort buttons.
                    let y = row_y(0);
                    if intersects(y) {
                        let atlas = &self.gui.atlas;
                        ore_ui::fill_argb(
                            batch,
                            atlas,
                            layout.list_x,
                            y,
                            layout.row_w,
                            row_h - 1.0,
                            ore_ui::BG_HEADER,
                        );
                        ore_ui::fill_argb(
                            batch,
                            atlas,
                            layout.list_x,
                            y + row_h - 1.0,
                            layout.row_w,
                            1.0,
                            ore_ui::BORDER_OUTER,
                        );
                        for (c, (_, sprite)) in COLUMNS.iter().enumerate() {
                            let x = layout.item_col_right(c) - 18.0;
                            let by = y + 2.0;
                            let is_sorted = self.stats_ui.sort.is_some_and(|(sc, _)| sc == c);
                            let hover = ore_ui::rect_contains_touch(
                                x,
                                by,
                                18.0,
                                18.0,
                                cursor.0,
                                cursor.1,
                            );
                            let variant = if is_sorted {
                                ore_ui::ButtonVariant::Primary
                            } else {
                                ore_ui::ButtonVariant::Secondary
                            };
                            ore_ui::button_frame(
                                batch, atlas, x, by, 18.0, 18.0, variant, true, hover, false,
                            );
                            batch.sprite(atlas, sprite, x, by);
                            if let Some((sc, order)) = self.stats_ui.sort
                                && sc == c
                            {
                                let s = if order < 0 {
                                    "gui/sprites/statistics/sort_down"
                                } else {
                                    "gui/sprites/statistics/sort_up"
                                };
                                batch.sprite(atlas, s, x, by);
                            }
                        }
                    }

                    for (i, item) in items.iter().enumerate() {
                        let y = row_y(i + 1);
                        if !intersects(y) {
                            continue;
                        }
                        let hovered = ore_ui::rect_contains(
                            layout.list_x,
                            y,
                            layout.row_w,
                            row_h - 1.0,
                            cursor.0,
                            cursor.1,
                        );
                        let row_bg = if hovered {
                            ore_ui::BTN_SECONDARY_ACTIVE
                        } else if i % 2 == 0 {
                            ore_ui::BG_PANEL
                        } else {
                            ore_ui::BG_PANEL_ELEVATED
                        };
                        {
                            let atlas = &self.gui.atlas;
                            ore_ui::fill_argb(
                                batch,
                                atlas,
                                layout.list_x,
                                y,
                                layout.row_w,
                                row_h - 1.0,
                                row_bg,
                            );
                            ore_ui::fill_argb(
                                batch,
                                atlas,
                                layout.list_x,
                                y + row_h - 1.0,
                                layout.row_w,
                                1.0,
                                ore_ui::BORDER_OUTER,
                            );
                            ore_ui::fill_argb(
                                batch,
                                atlas,
                                layout.list_x + 3.0,
                                y + 2.0,
                                18.0,
                                18.0,
                                ore_ui::BG_PANEL_DARK,
                            );
                            ore_ui::border_1px(
                                batch,
                                atlas,
                                layout.list_x + 3.0,
                                y + 2.0,
                                18.0,
                                18.0,
                                ore_ui::BORDER_OUTER,
                            );
                        }
                        let stack = ItemStack::new(item, 1);
                        self.draw_item(batch, &stack, layout.list_x + 4.0, y + 3.0);

                        let atlas = &self.gui.atlas;
                        let color = ore_ui::color(if i % 2 == 0 {
                            ore_ui::TEXT_PRIMARY
                        } else {
                            ore_ui::TEXT_SECONDARY
                        });
                        for (c, (ty, _)) in COLUMNS.iter().enumerate() {
                            let x = layout.item_col_right(c);
                            let block = c == 0
                                && self
                                    .res
                                    .items()
                                    .get(item)
                                    .is_some_and(|i| i.block.is_some());
                            let text = if c == 0 && !block {
                                Text::translate("stats.none", &[]).plain()
                            } else {
                                format(Format::Default, self.stats.get(ty, item))
                            };
                            let tw = HudBatch::text_width(atlas, &text);
                            batch.text(atlas, &text, x - tw, (y + 8.0).floor(), color, true);
                        }
                    }
                }
            }
            _ => {
                let mobs = self.stat_mobs();
                let atlas = &self.gui.atlas;
                if mobs.is_empty() {
                    let msg = Text::literal("No mob statistics yet");
                    let mw = atlas.font.width_text(&msg);
                    batch.text_styled(
                        atlas,
                        &msg,
                        (layout.list_x + (layout.row_w - mw) * 0.5).floor(),
                        (layout.top + (layout.bottom - layout.top - 8.0) * 0.5).floor(),
                        ore_ui::color(ore_ui::TEXT_MUTED),
                        true,
                    );
                }
                for (i, mob) in mobs.iter().enumerate() {
                    let y = row_y(i);
                    if !intersects(y) {
                        continue;
                    }
                    let card_h = row_h - 3.0;
                    let hovered = ore_ui::rect_contains(
                        layout.list_x,
                        y,
                        layout.row_w,
                        card_h,
                        cursor.0,
                        cursor.1,
                    );
                    ore_ui::card(
                        batch,
                        atlas,
                        layout.list_x,
                        y,
                        layout.row_w,
                        card_h,
                        false,
                        hovered,
                    );
                    let name = Text::translate(&format!("entity.{}", mob.replace(':', ".")), &[]);
                    batch.text_styled(
                        atlas,
                        &name,
                        layout.list_x + 6.0,
                        y + 4.0,
                        ore_ui::color(ore_ui::TEXT_PRIMARY),
                        true,
                    );
                    let kills = self.stats.get("killed", mob);
                    let by = self.stats.get("killed_by", mob);
                    let k = if kills == 0 {
                        Text::translate(
                            "stat_type.minecraft.killed.none",
                            std::slice::from_ref(&name),
                        )
                    } else {
                        Text::translate(
                            "stat_type.minecraft.killed",
                            &[Text::literal(kills.to_string()), name.clone()],
                        )
                    };
                    let b = if by == 0 {
                        Text::translate(
                            "stat_type.minecraft.killed_by.none",
                            std::slice::from_ref(&name),
                        )
                    } else {
                        Text::translate(
                            "stat_type.minecraft.killed_by",
                            &[name.clone(), Text::literal(by.to_string())],
                        )
                    };
                    let ck = ore_ui::color(if kills > 0 {
                        ore_ui::TEXT_SECONDARY
                    } else {
                        ore_ui::TEXT_MUTED
                    });
                    let cb = ore_ui::color(if by > 0 {
                        ore_ui::TEXT_SECONDARY
                    } else {
                        ore_ui::TEXT_MUTED
                    });
                    batch.text_styled(atlas, &k, layout.list_x + 12.0, y + 14.0, ck, true);
                    batch.text_styled(atlas, &b, layout.list_x + 12.0, y + 23.0, cb, true);
                }
            }
        }

        batch.clip_since(
            clip_start,
            layout.list_x,
            layout.top,
            layout.scrollbar_x - 2.0,
            layout.bottom,
        );

        let atlas = &self.gui.atlas;
        ore_ui::scrollbar(
            batch,
            atlas,
            layout.scrollbar_x,
            layout.top,
            layout.bottom,
            content,
            self.stats_ui.scroll.amount,
            layout.scrollbar_w,
        );

        let done_hover = ore_ui::rect_contains_touch(
            layout.done[0],
            layout.done[1],
            layout.done[2],
            layout.done[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::button_text(
            batch,
            atlas,
            layout.done[0],
            layout.done[1],
            layout.done[2],
            layout.done[3],
            &Text::translate("gui.done", &[]),
            ore_ui::ButtonVariant::Secondary,
            true,
            done_hover,
            false,
        );
    }

    pub(super) fn stats_click(&mut self, size: [u32; 2]) {
        // A press on the scrollbar holds it and clicks nothing else.
        if self.stats_press_scrollbar(size) {
            return;
        }
        let b = HudBatch::new(size);
        let (w, h, scale) = (b.width, b.height, b.scale);
        self.stats_ui.scale = scale.max(1.0);
        let layout = StatsLayout::new(w, h, scale);
        let (cx, cy) = self.cursor;

        if ore_ui::rect_contains_touch(
            layout.close[0],
            layout.close[1],
            layout.close[2],
            layout.close[3],
            cx,
            cy,
        ) || ore_ui::rect_contains_touch(
            layout.done[0],
            layout.done[1],
            layout.done[2],
            layout.done[3],
            cx,
            cy,
        ) {
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            self.screen = Screen::Paused;
            return;
        }

        if let Some(i) = ore_ui::tab_strip_hit(
            layout.tabs[0],
            layout.tabs[1],
            layout.tabs[2],
            layout.tabs[3],
            3,
            cx,
            cy,
        ) && self.stats_ui.tab != i
        {
            self.stats_ui.tab = i;
            self.stats_ui.scroll.amount = 0.0;
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            return;
        }

        if self.stats_ui.tab == 1 && cy >= layout.top && cy < layout.bottom {
            let y = layout.top + 2.0 - self.stats_ui.scroll.amount;
            for c in 0..COLUMNS.len() {
                let x = layout.item_col_right(c) - 18.0;
                if ore_ui::rect_contains_touch(x, y + 2.0, 18.0, 18.0, cx, cy) {
                    // sortByColumn: descending, ascending, off.
                    self.stats_ui.sort = match self.stats_ui.sort {
                        Some((sc, -1)) if sc == c => Some((c, 1)),
                        Some((sc, _)) if sc == c => None,
                        _ => Some((c, -1)),
                    };
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                    return;
                }
            }
        }
    }

    pub(super) fn stats_scroll(&mut self, amount: f32) {
        let (row_h, _) = self.stats_rows();
        let (w, h) = self.gui_size();
        let layout = StatsLayout::new(w, h, self.stats_ui.scale);
        let content = self.stats_content();
        self.stats_ui
            .scroll
            .wheel(amount, row_h / 2.0, layout.top, layout.bottom, content);
    }

    /// A press on the statistics list's scrollbar holds it
    /// (`AbstractSelectionList.updateScrolling`).
    pub(super) fn stats_press_scrollbar(&mut self, size: [u32; 2]) -> bool {
        let b = HudBatch::new(size);
        let (w, h, scale) = (b.width, b.height, b.scale);
        self.stats_ui.scale = scale.max(1.0);
        let layout = StatsLayout::new(w, h, scale);
        let content = self.stats_content();
        self.stats_ui.scroll.press(
            self.cursor,
            layout.scrollbar_x,
            layout.top,
            layout.bottom,
            content,
        )
    }

    /// The pointer moved while the scrollbar is held.
    pub(super) fn stats_drag(&mut self) {
        if !self.stats_ui.scroll.held() {
            return;
        }
        let (w, h) = self.gui_size();
        let layout = StatsLayout::new(w, h, self.stats_ui.scale);
        let content = self.stats_content();
        self.stats_ui
            .scroll
            .drag(self.cursor.1, layout.top, layout.bottom, content);
    }

    /// The button came up: the scrollbar lets go.
    pub(super) fn stats_release(&mut self) {
        self.stats_ui.scroll.release();
    }
}
