//! The Advancements screen (`AdvancementsScreen`, `AdvancementTab`,
//! `AdvancementWidget`): one tab per displayed root, the tree laid out by
//! `TreeNodePosition`, panned in 2D or scrolled inside a Bedrock Ore UI
//! `inset_well` frame, with tap-to-pin detail cards on touch and hover
//! tooltips on desktop.
use super::{Game, Screen, advancements::text_of};
use horizon_client::{
    advancements::{Frame, Tree},
    hud::HudBatch,
    items::ItemStack,
    ore_ui,
    text::{Style, Text},
};
use std::sync::Arc;

const DEFAULT_VIEW_W: i32 = 234;
const DEFAULT_VIEW_H: i32 = 113;
const DRAG_THRESHOLD: f32 = 3.0;
const PAN_MARGIN: i32 = 16;

/// The roots in the order the tabs appear.
const TAB_ORDER: [&str; 5] = [
    "minecraft:story/root",
    "minecraft:nether/root",
    "minecraft:end/root",
    "minecraft:adventure/root",
    "minecraft:husbandry/root",
];

fn frame_sprite(frame: Frame, obtained: bool) -> &'static str {
    match (frame, obtained) {
        (Frame::Task, true) => "gui/sprites/advancements/task_frame_obtained",
        (Frame::Task, false) => "gui/sprites/advancements/task_frame_unobtained",
        (Frame::Goal, true) => "gui/sprites/advancements/goal_frame_obtained",
        (Frame::Goal, false) => "gui/sprites/advancements/goal_frame_unobtained",
        (Frame::Challenge, true) => "gui/sprites/advancements/challenge_frame_obtained",
        (Frame::Challenge, false) => "gui/sprites/advancements/challenge_frame_unobtained",
    }
}

/// The layout of the loaded tree, cached per tree.
struct Cache {
    tree: Arc<Tree>,
    kids: Vec<Vec<usize>>,
    /// Widget pixel position (`x * 28`, `y * 27`).
    pos: Vec<Option<(i32, i32)>>,
}

#[derive(Default)]
pub(super) struct AdvUi {
    cache: Option<Cache>,
    /// The selected tab's root advancement (kept between openings).
    tab: Option<usize>,
    /// Scroll offset of the selected tab; `None` until centred.
    scroll: Option<(f64, f64)>,
    hovered: Option<usize>,
    /// Node selected/pinned by tapping or clicking it (shows the Ore UI detail card).
    pinned: Option<usize>,
    /// The cursor at the last drag step while the left button is down.
    drag: Option<(f32, f32)>,
    /// Where the current pointer press started inside the tree viewport.
    drag_start: Option<(f32, f32)>,
    /// Whether the pointer moved past the tap threshold into a 2D pan drag.
    dragged: bool,
    /// Last rendered inner viewport size (GUI pixels) for scroll clamping.
    viewport: (i32, i32),
    /// Last rendered GUI scale for touch wheel-to-pixel conversion.
    scale: f32,
    from_pause: bool,
}

/// What the current frame shows: tabs, the visible widgets of the
/// selected one (tree order) and its bounds.
struct View {
    tabs: Vec<usize>,
    widgets: Vec<usize>,
    parent: Vec<Option<usize>>,
    bounds: (i32, i32, i32, i32),
}

/// Shared Ore UI screen geometry so drawing and hit-testing always match.
struct AdvLayout {
    panel: [f32; 4],
    header: [f32; 4],
    close: [f32; 4],
    tabs: Option<[f32; 4]>,
    well: [f32; 4],
    done: [f32; 4],
    /// Clipped inner viewport of the tree well.
    ix: f32,
    iy: f32,
    iw: f32,
    ih: f32,
}

impl AdvLayout {
    fn new(w: f32, h: f32, scale: f32, has_tabs: bool) -> Self {
        let insets = if ore_ui::mobile_ui_active() {
            ore_ui::safe_insets_gui(scale)
        } else {
            ore_ui::SafeInsets::default()
        };
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let (panel_w, panel_h) = if ore_ui::mobile_ui_active() {
            let margin = 6.0;
            (
                (sw - margin * 2.0).max(200.0).floor(),
                (sh - margin * 2.0).max(140.0).floor(),
            )
        } else {
            let margin = 12.0;
            (
                (sw - margin * 2.0).clamp(260.0, 460.0).floor(),
                (sh - margin * 2.0).clamp(180.0, 310.0).floor(),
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

        let tabs = has_tabs.then(|| {
            [
                panel_x + 2.0,
                header[1] + header_h,
                (panel_w - 4.0).max(0.0),
                22.0,
            ]
        });

        let done_w = 160.0f32.min((panel_w - 20.0).max(60.0)).floor();
        let done = [
            (panel_x + (panel_w - done_w) * 0.5).floor(),
            panel_y + panel_h - 24.0,
            done_w,
            20.0,
        ];

        let well_top = tabs.map_or(header[1] + header_h, |t| t[1] + t[3]) + 4.0;
        let well_x = panel_x + 6.0;
        let well_w = (panel_w - 12.0).max(40.0);
        let well_h = (done[1] - 4.0 - well_top).max(40.0);
        let well = [well_x, well_top, well_w, well_h];

        let ix = well_x + 3.0;
        let iy = well_top + 3.0;
        let iw = (well_w - 6.0).max(1.0);
        let ih = (well_h - 6.0).max(1.0);

        Self {
            panel: [panel_x, panel_y, panel_w, panel_h],
            header,
            close,
            tabs,
            well,
            done,
            ix,
            iy,
            iw,
            ih,
        }
    }
}

/// Geometry of the pinned Ore UI detail card.
struct DetailCardLayout {
    rect: [f32; 4],
    close: [f32; 4],
    title_lines: Vec<Text>,
    desc_lines: Vec<Text>,
    progress: Option<(usize, usize)>,
}

impl Game<'_> {
    pub(super) fn open_advancements(&mut self, from_pause: bool) {
        self.load_advancements();
        let tab = self.adv_ui.tab;
        self.adv_ui = AdvUi {
            cache: self.adv_ui.cache.take(),
            tab,
            viewport: (DEFAULT_VIEW_W, DEFAULT_VIEW_H),
            scale: 1.0,
            from_pause,
            ..Default::default()
        };
        self.screen = Screen::Advancements;
        self.capture(false);
    }

    pub(super) fn close_advancements(&mut self) {
        if self.adv_ui.from_pause {
            self.screen = Screen::Paused;
        } else {
            self.screen = Screen::Playing;
            self.capture(true);
        }
    }

    fn adv_cache(&mut self) {
        if self
            .adv_ui
            .cache
            .as_ref()
            .is_some_and(|c| Arc::ptr_eq(&c.tree, &self.adv.tree))
        {
            return;
        }
        let tree = self.adv.tree.clone();
        let kids = tree.children();
        // A server's advancements come placed (`DisplayInfo` x, y).
        let pos = match &self.adv.positions {
            Some(server) => server
                .iter()
                .map(|&(x, y)| Some(((x * 28.0).floor() as i32, (y * 27.0).floor() as i32)))
                .collect(),
            None => tree
                .layout()
                .into_iter()
                .map(|p| p.map(|(x, y)| (x * 28, (y * 27.0).floor() as i32)))
                .collect(),
        };
        self.adv_ui.cache = Some(Cache { tree, kids, pos });
    }

    fn adv_done(&self, i: usize) -> bool {
        self.adv.progress.done(&self.adv.tree.list[i])
    }

    fn adv_view(&mut self) -> View {
        self.adv_cache();
        let Some(c) = self.adv_ui.cache.as_ref() else {
            return View {
                tabs: Vec::new(),
                widgets: Vec::new(),
                parent: Vec::new(),
                bounds: (0, 0, 0, 0),
            };
        };
        let tree = &c.tree;
        // A server sends only what the player may see.
        let visible = if self.adv.positions.is_some() {
            vec![true; tree.list.len()]
        } else {
            tree.visible(&c.kids, |i| self.adv.progress.done(&tree.list[i]))
        };
        // AdvancementTab.create: a displayed root with a background.
        let mut tabs: Vec<usize> = (0..tree.list.len())
            .filter(|&i| {
                let a = &tree.list[i];
                a.parent.is_none()
                    && visible[i]
                    && a.display.as_ref().is_some_and(|d| d.background.is_some())
            })
            .collect();
        tabs.sort_by_key(|&i| {
            let id = &tree.list[i].id;
            (
                TAB_ORDER
                    .iter()
                    .position(|r| r == id)
                    .unwrap_or(TAB_ORDER.len()),
                id.clone(),
            )
        });
        tabs.truncate(26);
        let tab = self
            .adv_ui
            .tab
            .filter(|t| tabs.contains(t))
            .or_else(|| tabs.first().copied());
        let mut parent = vec![None; tree.list.len()];
        let mut widgets = Vec::new();
        let mut bounds = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        if let Some(t) = tab {
            // Tree order from the root, nearest displayed ancestor as parent.
            let mut stack = vec![(t, None::<usize>)];
            while let Some((i, up)) = stack.pop() {
                let shown = visible[i] && tree.list[i].display.is_some() && c.pos[i].is_some();
                let next = if shown {
                    parent[i] = up;
                    widgets.push(i);
                    let (x, y) = c.pos[i].unwrap_or_default();
                    bounds.0 = bounds.0.min(x);
                    bounds.1 = bounds.1.min(y);
                    bounds.2 = bounds.2.max(x + 28);
                    bounds.3 = bounds.3.max(y + 27);
                    Some(i)
                } else {
                    up
                };
                for &k in c.kids[i].iter().rev() {
                    stack.push((k, next));
                }
            }
        }
        self.adv_ui.tab = tab;
        if let Some(pinned) = self.adv_ui.pinned
            && !widgets.contains(&pinned)
        {
            self.adv_ui.pinned = None;
        }
        View {
            tabs,
            widgets,
            parent,
            bounds,
        }
    }

    fn adv_ensure_scroll(&mut self, view: &View, iw: i32, ih: i32) {
        if self.adv_ui.scroll.is_none() && !view.widgets.is_empty() {
            let (min_x, min_y, max_x, max_y) = view.bounds;
            self.adv_ui.scroll = Some((
                f64::from(iw / 2 - (max_x + min_x) / 2),
                f64::from(ih / 2 - (max_y + min_y) / 2),
            ));
        }
    }

    /// Pan the tree smoothly in 2D (`dx`, `dy`) while clamping cleanly against
    /// the current viewport without ever inverting clamp bounds or blocking an
    /// axis.
    fn adv_scroll_by(&mut self, view: &View, dx: f64, dy: f64) {
        if view.widgets.is_empty() {
            return;
        }
        let (iw, ih) = (
            self.adv_ui.viewport.0.max(1),
            self.adv_ui.viewport.1.max(1),
        );
        self.adv_ensure_scroll(view, iw, ih);
        let Some((sx, sy)) = self.adv_ui.scroll.as_mut() else {
            return;
        };
        let (min_x, min_y, max_x, max_y) = view.bounds;
        let ax = f64::from(iw - max_x - PAN_MARGIN);
        let bx = f64::from(-min_x + PAN_MARGIN);
        *sx = (*sx + dx).clamp(ax.min(bx), ax.max(bx));

        let ay = f64::from(ih - max_y - PAN_MARGIN);
        let by = f64::from(-min_y + PAN_MARGIN);
        *sy = (*sy + dy).clamp(ay.min(by), ay.max(by));
    }

    /// Find the visible advancement node under `pos` inside the tree viewport.
    fn adv_hit_node(
        &self,
        view: &View,
        layout: &AdvLayout,
        sx: i32,
        sy: i32,
        pos: (f32, f32),
    ) -> Option<usize> {
        if !ore_ui::rect_contains(layout.ix, layout.iy, layout.iw, layout.ih, pos.0, pos.1) {
            return None;
        }
        let cache = self.adv_ui.cache.as_ref()?;
        for &i in view.widgets.iter().rev() {
            let hidden = self.adv.tree.list[i]
                .display
                .as_ref()
                .is_some_and(|d| d.hidden);
            if hidden && !self.adv_done(i) {
                continue;
            }
            let Some((nx, ny)) = cache.pos[i] else {
                continue;
            };
            let fx = layout.ix + (sx + nx) as f32 + 3.0;
            let fy = layout.iy + (sy + ny) as f32;
            if ore_ui::rect_contains_touch(fx, fy, 26.0, 26.0, pos.0, pos.1) {
                return Some(i);
            }
        }
        None
    }

    /// Compute layout and wrapped text for a pinned node's Ore UI detail card.
    fn adv_detail_card_layout(&self, layout: &AdvLayout, i: usize) -> Option<DetailCardLayout> {
        let a = self.adv.tree.list.get(i)?;
        let d = a.display.as_ref()?;
        let font = &self.gui.atlas.font;
        let cw = (layout.iw - 12.0).clamp(160.0, 280.0).floor();
        let title_max_w = (cw - 60.0).max(60.0);
        let desc_max_w = (cw - 16.0).max(80.0);

        let mut title_lines = font.split(&text_of(&d.title), title_max_w);
        title_lines.truncate(2);
        let desc_color = match d.frame {
            Frame::Challenge => 0xAA00AA,
            _ => 0x55FF55,
        };
        let desc = text_of(&d.description).with_style(&Style::color(desc_color));
        let mut desc_lines = font.split(&desc, desc_max_w);
        desc_lines.truncate(4);

        let (got, total) = self.adv.progress.counts(a);
        let progress = (total > 1 && !a.criteria.is_empty()).then_some((got, total));

        let header_h = (title_lines.len().max(1) as f32 * 10.0 + 10.0).max(28.0);
        let desc_h = if desc_lines.is_empty() {
            0.0
        } else {
            desc_lines.len() as f32 * 9.0 + 4.0
        };
        let prog_h = if progress.is_some() { 16.0 } else { 0.0 };
        let ch = (8.0 + header_h + desc_h + prog_h + 6.0)
            .min((layout.ih - 8.0).max(48.0))
            .floor();
        let cx = (layout.ix + (layout.iw - cw) * 0.5).floor();
        let cy = (layout.iy + layout.ih - ch - 6.0)
            .max(layout.iy + 4.0)
            .floor();
        let close = [cx + cw - 20.0, cy + 4.0, 16.0, 16.0];

        Some(DetailCardLayout {
            rect: [cx, cy, cw, ch],
            close,
            title_lines,
            desc_lines,
            progress,
        })
    }

    /// Build tooltip lines for desktop hover over an advancement node.
    fn adv_tooltip_lines(&self, i: usize) -> Vec<Text> {
        let Some(a) = self.adv.tree.list.get(i) else {
            return Vec::new();
        };
        let Some(d) = a.display.as_ref() else {
            return Vec::new();
        };
        let font = &self.gui.atlas.font;
        let mut lines = font.split(&text_of(&d.title), 180.0);
        let desc_color = match d.frame {
            Frame::Challenge => 0xAA00AA,
            _ => 0x55FF55,
        };
        let desc = text_of(&d.description).with_style(&Style::color(desc_color));
        lines.extend(font.split(&desc, 180.0));
        let (got, total) = self.adv.progress.counts(a);
        if total > 1 && !a.criteria.is_empty() {
            lines.push(Text::translate(
                "advancements.progress",
                &[
                    Text::literal(got.to_string()),
                    Text::literal(total.to_string()),
                ],
            ));
        }
        lines
    }

    pub(super) fn draw_advancements(&mut self, batch: &mut HudBatch) {
        let (w, h, scale) = (batch.width, batch.height, batch.scale);
        let view = self.adv_view();
        let has_tabs = view.tabs.len() > 1;
        let layout = AdvLayout::new(w, h, scale, has_tabs);
        self.adv_ui.viewport = (layout.iw.floor() as i32, layout.ih.floor() as i32);
        self.adv_ui.scale = scale.max(1.0);
        self.adv_ensure_scroll(&view, self.adv_ui.viewport.0, self.adv_ui.viewport.1);

        let (sx, sy) = self.adv_ui.scroll.unwrap_or_default();
        let (sx, sy) = (sx.floor() as i32, sy.floor() as i32);
        self.adv_ui.hovered = self.adv_hit_node(&view, &layout, sx, sy, self.cursor);

        let tree = self.adv.tree.clone();
        let tab = self.adv_ui.tab;
        let cursor = self.cursor;

        // Backdrop + outer Ore UI panel + header + close button.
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
            let header_title = tab
                .and_then(|t| tree.list[t].display.as_ref())
                .map_or_else(
                    || Text::translate("gui.advancements", &[]),
                    |d| text_of(&d.title),
                );
            ore_ui::header_bar_text(
                batch,
                atlas,
                layout.header[0],
                layout.header[1],
                layout.header[2],
                layout.header[3],
                &header_title,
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

            // Ore UI tab strip.
            if let Some(tabs_rect) = layout.tabs {
                let labels_owned: Vec<String> = view
                    .tabs
                    .iter()
                    .map(|&t| {
                        tree.list[t]
                            .display
                            .as_ref()
                            .map_or_else(|| "Tab".to_owned(), |d| text_of(&d.title).plain())
                    })
                    .collect();
                let labels: Vec<&str> = labels_owned.iter().map(String::as_str).collect();
                let active_idx = tab
                    .and_then(|t| view.tabs.iter().position(|&x| x == t))
                    .unwrap_or(0);
                let hovered_idx = ore_ui::tab_strip_hit(
                    tabs_rect[0],
                    tabs_rect[1],
                    tabs_rect[2],
                    tabs_rect[3],
                    view.tabs.len(),
                    cursor.0,
                    cursor.1,
                );
                ore_ui::tab_strip(
                    batch,
                    atlas,
                    tabs_rect[0],
                    tabs_rect[1],
                    tabs_rect[2],
                    tabs_rect[3],
                    &labels,
                    active_idx,
                    hovered_idx,
                );
            }

            // Recessed Ore UI tree frame.
            ore_ui::inset_well(
                batch,
                atlas,
                layout.well[0],
                layout.well[1],
                layout.well[2],
                layout.well[3],
            );
        }

        // Advancement tree inside the clipped inset well.
        match tab {
            None => {
                let atlas = &self.gui.atlas;
                let mid = layout.ix + layout.iw * 0.5;
                for (key, y) in [
                    ("advancements.empty", layout.iy + layout.ih * 0.5 - 8.0),
                    ("advancements.sad_label", layout.iy + layout.ih - 14.0),
                ] {
                    let t = Text::translate(key, &[]);
                    let tw = atlas.font.width_text(&t);
                    batch.text_styled(
                        atlas,
                        &t,
                        (mid - tw / 2.0).floor(),
                        y.floor(),
                        ore_ui::color(ore_ui::TEXT_SECONDARY),
                        true,
                    );
                }
            }
            Some(root) => {
                let start = batch.vertices.len();
                let bg = tree.list[root]
                    .display
                    .as_ref()
                    .and_then(|d| d.background.clone())
                    .unwrap_or_default();
                let bg = bg.strip_prefix("minecraft:").unwrap_or(&bg).to_owned();
                let (l, t) = ((sx % 16) as f32, (sy % 16) as f32);
                let tiles_x = (layout.iw / 16.0).ceil() as i32 + 2;
                let tiles_y = (layout.ih / 16.0).ceil() as i32 + 2;
                let all = self
                    .adv_ui
                    .cache
                    .as_ref()
                    .map(|c| c.pos.clone())
                    .unwrap_or_default();
                let pos = |i: usize| all.get(i).copied().flatten().unwrap_or_default();
                let (ox, oy) = (layout.ix as i32 + sx, layout.iy as i32 + sy);

                {
                    let atlas = &self.gui.atlas;
                    for tx in -1..=tiles_x {
                        for ty in -1..=tiles_y {
                            batch.sprite_scaled(
                                atlas,
                                &bg,
                                layout.ix + l + 16.0 * tx as f32,
                                layout.iy + t + 16.0 * ty as f32,
                                16.0,
                                16.0,
                                u32::MAX,
                            );
                        }
                    }
                    // Subtle dark scrim so Ore UI node frames and connectors stay crisp.
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        layout.ix,
                        layout.iy,
                        layout.iw,
                        layout.ih,
                        0x4014_1417,
                    );

                    for background in [true, false] {
                        let hline = |batch: &mut HudBatch, x0: i32, x1: i32, y: i32, col: u32| {
                            let (a, b) = (x0.min(x1), x0.max(x1));
                            batch.fill(atlas, a as f32, y as f32, (b + 1 - a) as f32, 1.0, col);
                        };
                        let vline = |batch: &mut HudBatch, x: i32, y0: i32, y1: i32, col: u32| {
                            let (a, b) = (y0.min(y1), y0.max(y1));
                            if b > a + 1 {
                                batch.fill(
                                    atlas,
                                    x as f32,
                                    (a + 1) as f32,
                                    1.0,
                                    (b - a - 1) as f32,
                                    col,
                                );
                            }
                        };
                        for &i in &view.widgets {
                            let Some(p) = view.parent[i] else {
                                continue;
                            };
                            let col = if background {
                                ore_ui::color(ore_ui::BORDER_OUTER)
                            } else if self.adv_done(i) {
                                ore_ui::color(ore_ui::ACCENT_GREEN_BRIGHT)
                            } else {
                                ore_ui::color(ore_ui::TEXT_PRIMARY)
                            };
                            let (px, py) = pos(p);
                            let (mx, my) = pos(i);
                            let dep_x = ox + px + 13;
                            let split_x = ox + px + 26 + 4;
                            let dep_y = oy + py + 13;
                            let (my_x, my_y) = (ox + mx + 13, oy + my + 13);
                            if background {
                                hline(batch, split_x, dep_x, dep_y - 1, col);
                                hline(batch, split_x + 1, dep_x, dep_y, col);
                                hline(batch, split_x, dep_x, dep_y + 1, col);
                                hline(batch, my_x, split_x - 1, my_y - 1, col);
                                hline(batch, my_x, split_x - 1, my_y, col);
                                hline(batch, my_x, split_x - 1, my_y + 1, col);
                                vline(batch, split_x - 1, my_y, dep_y, col);
                                vline(batch, split_x + 1, my_y, dep_y, col);
                            } else {
                                hline(batch, split_x, dep_x, dep_y, col);
                                hline(batch, my_x, split_x, my_y, col);
                                vline(batch, split_x, my_y, dep_y, col);
                            }
                        }
                    }
                }

                for &i in &view.widgets {
                    let a = &tree.list[i];
                    let Some(d) = &a.display else { continue };
                    let done = self.adv_done(i);
                    if d.hidden && !done {
                        continue;
                    }
                    let (nx, ny) = pos(i);
                    let (x, y) = ((ox + nx) as f32, (oy + ny) as f32);
                    let is_pinned = self.adv_ui.pinned == Some(i);
                    let is_hovered = self.adv_ui.hovered == Some(i);
                    {
                        let atlas = &self.gui.atlas;
                        batch.sprite_scaled(
                            atlas,
                            frame_sprite(d.frame, done),
                            x + 3.0,
                            y,
                            26.0,
                            26.0,
                            u32::MAX,
                        );
                        if is_pinned {
                            ore_ui::border_2px(
                                batch,
                                atlas,
                                x + 2.0,
                                y - 1.0,
                                28.0,
                                28.0,
                                ore_ui::ACCENT_GREEN_BRIGHT,
                            );
                        } else if is_hovered {
                            ore_ui::border_1px(
                                batch,
                                atlas,
                                x + 2.0,
                                y - 1.0,
                                28.0,
                                28.0,
                                ore_ui::TEXT_PRIMARY,
                            );
                        }
                    }
                    let icon = ItemStack::new(&d.icon, 1);
                    self.draw_item(batch, &icon, x + 8.0, y + 5.0);
                }

                batch.clip_since(
                    start,
                    layout.ix,
                    layout.iy,
                    layout.ix + layout.iw,
                    layout.iy + layout.ih,
                );
            }
        }

        // Done button.
        {
            let atlas = &self.gui.atlas;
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

        // Pinned detail card (tap-to-select on mobile/touch or click on desktop).
        if let Some(pinned) = self.adv_ui.pinned {
            self.draw_adv_detail_card(batch, &layout, pinned);
        } else if !self.touch_active()
            && let Some(hovered) = self.adv_ui.hovered
        {
            let lines = self.adv_tooltip_lines(hovered);
            ore_ui::tooltip_card(batch, &self.gui.atlas, &lines, cursor);
        }
    }

    /// Draw the pinned advancement's crisp Ore UI detail card inside the tree frame.
    fn draw_adv_detail_card(&mut self, batch: &mut HudBatch, layout: &AdvLayout, i: usize) {
        let Some(card) = self.adv_detail_card_layout(layout, i) else {
            return;
        };
        let done = self.adv_done(i);
        let Some((frame, icon_id)) = self
            .adv
            .tree
            .list
            .get(i)
            .and_then(|a| a.display.as_ref())
            .map(|d| (d.frame, d.icon.clone()))
        else {
            return;
        };
        let [cx, cy, cw, ch] = card.rect;
        let cursor = self.cursor;

        {
            let atlas = &self.gui.atlas;
            ore_ui::panel(batch, atlas, cx, cy, cw, ch, true);
            let accent = if done {
                ore_ui::ACCENT_GREEN_BRIGHT
            } else {
                ore_ui::BORDER_BEVEL_LIGHT
            };
            ore_ui::fill_argb(batch, atlas, cx + 2.0, cy + 2.0, (cw - 4.0).max(0.0), 2.0, accent);

            let close_hover = ore_ui::rect_contains_touch(
                card.close[0],
                card.close[1],
                card.close[2],
                card.close[3],
                cursor.0,
                cursor.1,
            );
            ore_ui::close_button(
                batch,
                atlas,
                card.close[0],
                card.close[1],
                card.close[2],
                close_hover,
                false,
            );

            batch.sprite_scaled(
                atlas,
                frame_sprite(frame, done),
                cx + 6.0,
                cy + 6.0,
                26.0,
                26.0,
                u32::MAX,
            );
        }

        let icon = ItemStack::new(&icon_id, 1);
        self.draw_item(batch, &icon, cx + 11.0, cy + 11.0);

        let atlas = &self.gui.atlas;
        let text_start = batch.vertices.len();
        let mut ty = cy + 8.0;
        let title_col = ore_ui::color(ore_ui::TEXT_PRIMARY);
        for line in &card.title_lines {
            batch.text_styled(atlas, line, cx + 36.0, ty, title_col, true);
            ty += 10.0;
        }
        let status_y = ty.max(cy + 18.0);
        if done {
            batch.text(
                atlas,
                "Completed",
                cx + 36.0,
                status_y,
                ore_ui::color(ore_ui::ACCENT_GREEN_BRIGHT),
                true,
            );
        }
        let mut dy = (cy + 36.0).max(status_y + 10.0);
        let desc_col = ore_ui::color(ore_ui::TEXT_SECONDARY);
        for line in &card.desc_lines {
            batch.text_styled(atlas, line, cx + 8.0, dy, desc_col, true);
            dy += 9.0;
        }
        if let Some((got, total)) = card.progress {
            let py = (dy + 3.0).min(cy + ch - 14.0);
            let label = format!("{got}/{total}");
            let lw = HudBatch::text_width(atlas, &label);
            let bar_w = (cw - 16.0 - lw - 6.0).max(32.0);
            let frac = if total == 0 {
                0.0
            } else {
                got as f32 / total as f32
            };
            ore_ui::progress_bar(batch, atlas, cx + 8.0, py, bar_w, 10.0, frac);
            batch.text(
                atlas,
                &label,
                cx + 8.0 + bar_w + 6.0,
                py + 1.0,
                ore_ui::color(ore_ui::TEXT_PRIMARY),
                true,
            );
        }
        batch.clip_since(text_start, cx + 2.0, cy + 2.0, cx + cw - 2.0, cy + ch - 2.0);
    }

    /// A left button press or release.
    pub(super) fn advancements_mouse(&mut self, pressed: bool, size: [u32; 2]) {
        let b = HudBatch::new(size);
        let (w, h, scale) = (b.width, b.height, b.scale);
        let view = self.adv_view();
        let layout = AdvLayout::new(w, h, scale, view.tabs.len() > 1);
        self.adv_ui.viewport = (layout.iw.floor() as i32, layout.ih.floor() as i32);
        self.adv_ui.scale = scale.max(1.0);
        self.adv_ensure_scroll(&view, self.adv_ui.viewport.0, self.adv_ui.viewport.1);

        if !pressed {
            let was_dragged = self.adv_ui.dragged;
            let had_start = self.adv_ui.drag_start.take().is_some();
            self.adv_ui.drag = None;
            self.adv_ui.dragged = false;
            if !was_dragged && had_start {
                let (sx, sy) = self.adv_ui.scroll.unwrap_or_default();
                let tapped = self.adv_hit_node(
                    &view,
                    &layout,
                    sx.floor() as i32,
                    sy.floor() as i32,
                    self.cursor,
                );
                if let Some(node) = tapped {
                    self.adv_ui.pinned = if self.adv_ui.pinned == Some(node) {
                        None
                    } else {
                        Some(node)
                    };
                    self.audio
                        .play("minecraft:ui.button.click", None, 0.25, 1.0);
                } else {
                    self.adv_ui.pinned = None;
                }
            }
            return;
        }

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
            self.close_advancements();
            return;
        }

        // Pinned detail card close / consume click.
        if let Some(pinned) = self.adv_ui.pinned
            && let Some(card) = self.adv_detail_card_layout(&layout, pinned)
        {
            if ore_ui::rect_contains_touch(
                card.close[0],
                card.close[1],
                card.close[2],
                card.close[3],
                cx,
                cy,
            ) {
                self.adv_ui.pinned = None;
                self.audio
                    .play("minecraft:ui.button.click", None, 0.25, 1.0);
                return;
            }
            if ore_ui::rect_contains(
                card.rect[0],
                card.rect[1],
                card.rect[2],
                card.rect[3],
                cx,
                cy,
            ) {
                return;
            }
        }

        if let Some(tabs_rect) = layout.tabs
            && let Some(idx) = ore_ui::tab_strip_hit(
                tabs_rect[0],
                tabs_rect[1],
                tabs_rect[2],
                tabs_rect[3],
                view.tabs.len(),
                cx,
                cy,
            )
            && let Some(&t) = view.tabs.get(idx)
        {
            if self.adv_ui.tab != Some(t) {
                self.adv_ui.tab = Some(t);
                self.adv_ui.scroll = None;
                self.adv_ui.pinned = None;
            }
            self.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0);
            return;
        }

        if ore_ui::rect_contains(
            layout.well[0],
            layout.well[1],
            layout.well[2],
            layout.well[3],
            cx,
            cy,
        ) {
            self.adv_ui.drag = Some(self.cursor);
            self.adv_ui.drag_start = Some(self.cursor);
            self.adv_ui.dragged = false;
        } else {
            self.adv_ui.pinned = None;
        }
    }

    /// 2D drag panning (`CursorMoved` while left button is held): pans both X
    /// and Y smoothly with zero dropped initial delta once past tap slop.
    pub(super) fn advancements_drag(&mut self) {
        let Some(last) = self.adv_ui.drag else {
            return;
        };
        let cur = self.cursor;
        if !self.adv_ui.dragged {
            let start = self.adv_ui.drag_start.unwrap_or(last);
            if (cur.0 - start.0).hypot(cur.1 - start.1) < DRAG_THRESHOLD {
                return;
            }
            self.adv_ui.dragged = true;
            let (dx, dy) = (cur.0 - start.0, cur.1 - start.1);
            self.adv_ui.drag = Some(cur);
            let view = self.adv_view();
            self.adv_scroll_by(&view, f64::from(dx), f64::from(dy));
            return;
        }
        let (dx, dy) = (cur.0 - last.0, cur.1 - last.1);
        self.adv_ui.drag = Some(cur);
        if dx != 0.0 || dy != 0.0 {
            let view = self.adv_view();
            self.adv_scroll_by(&view, f64::from(dx), f64::from(dy));
        }
    }

    /// Wheel / touch vertical scroll input: maps touch `MouseWheel` pixel
    /// deltas 1:1 back to GUI pixels so vertical touch drags pan smoothly
    /// alongside 2D pointer drags.
    pub(super) fn advancements_scroll(&mut self, x: f32, y: f32) {
        let view = self.adv_view();
        let step = if self.touch_active() {
            f64::from((60.0 / self.adv_ui.scale.max(1.0)).clamp(12.0, 40.0))
        } else {
            16.0
        };
        self.adv_scroll_by(&view, f64::from(x) * step, f64::from(y) * step);
    }
}
