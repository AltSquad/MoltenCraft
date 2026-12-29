//! The resource pack screen (`PackSelectionScreen` with its two
//! `TransferableSelectionList`s, search box and buttons) and the
//! `ConfirmScreen` an incompatible pack opens, as vanilla's state machine:
//! clicks, the mouse wheel and typing change the selection model, the lists'
//! entries, scroll, selection and focus as the vanilla widgets do, and
//! [`PackScreen::draw`] gives the screen's GUI calls. The game shows it;
//! tools/test_pack_screen_parity.py compares it with vanilla.
use crate::{
    font::Patch,
    hud::{HudAtlas, HudBatch, PACK_ICON_SIZE, PACK_ICON_SLOTS},
    ore_ui,
    packs::{Position, Selectable, SelectionModel},
    screen_draw::{self as d, Draw, Measure, TextField},
    text::{Style, Text},
};
use std::{collections::HashMap, sync::Arc};

/// `PackCompatibility`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compat {
    Compatible,
    TooOld,
    TooNew,
    Unknown,
}

impl Compat {
    fn key(self) -> &'static str {
        match self {
            Compat::TooOld => "old",
            Compat::TooNew => "new",
            Compat::Unknown => "unknown",
            Compat::Compatible => "compatible",
        }
    }
}
/// `PackSource`: how the description is decorated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Default,
    BuiltIn,
    Feature,
    World,
    Server,
}

/// A pack as the screen shows it.
#[derive(Clone, Debug)]
pub struct PackInfo {
    pub id: String,
    pub title: Text,
    pub description: Text,
    /// The description component's own (root) style.
    pub description_style: Style,
    pub source: Source,
    pub compat: Compat,
    /// The pack's `pack.png` ([`load_icon`]); none draws `unknown_pack`.
    pub icon: Option<Arc<[u8]>>,
    pub required: bool,
    pub position: Position,
    pub fixed: bool,
}
impl PackInfo {
    pub fn selectable(&self) -> Selectable {
        Selectable {
            id: self.id.clone(),
            required: self.required,
            position: self.position,
            fixed: self.fixed,
            compatible: self.compat == Compat::Compatible,
        }
    }
    /// `PackSource.decorate` merged with the entry's grey
    /// (`getExtendedDescription`, `ComponentUtils.mergeStyles`), and the style of
    /// its root, which the ellipsis of a cut description takes.
    fn extended_description(&self) -> (Text, Style) {
        let gray = Style::color(0x808080);
        let key = match self.source {
            Source::Default => {
                let mut root = self.description_style.clone();
                root.inherit(&gray);
                return (self.description.clone().with_style(&gray), root);
            }
            Source::BuiltIn => "pack.source.builtin",
            Source::Feature => "pack.source.feature",
            Source::World => "pack.source.world",
            Source::Server => "pack.source.server",
        };
        let t = Text::translate(
            "pack.nameAndSource",
            &[self.description.clone(), Text::translate(key, &[])],
        )
        .with_color(d::GRAY);
        (t, Style::color(d::GRAY))
    }
}
/// A `pack.png` as the pack screen draws it: RGBA, stretched to a
/// `PACK_ICON_SIZE` square by nearest texels, as vanilla's icon texture is
/// sampled into its 32x32 square. None when it does not decode, where
/// `loadPackIcon` falls back to `unknown_pack`.
pub fn load_icon(png: &[u8]) -> Option<Arc<[u8]>> {
    let (w, h, rgba) = crate::hud::decode_bytes(png).ok()?;
    if w == 0 || h == 0 {
        return None;
    }
    let size = u64::from(PACK_ICON_SIZE);
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let sy = ((2 * y + 1) * u64::from(h) / (2 * size)) as usize;
        for x in 0..size {
            let sx = ((2 * x + 1) * u64::from(w) / (2 * size)) as usize;
            let at = (sy * w as usize + sx) * 4;
            out.extend_from_slice(&rgba[at..at + 4]);
        }
    }
    Some(out.into())
}
/// `PackSelectionScreen.loadPackIcon`'s texture for a pack with an icon.
pub fn icon_texture(id: &str) -> String {
    let sanitized: String = id
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || "_-./".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let bytes: Vec<u8> = id.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let hash: String = crate::skins::sha1(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("pack/{sanitized}/{hash}/icon")
}

#[derive(Clone, Debug, PartialEq)]
enum Row {
    Header,
    Pack(String),
}
#[derive(Clone, Debug)]
struct Entry {
    row: Row,
    y: i32,
    height: i32,
}
/// A `TransferableSelectionList`.
#[derive(Clone, Debug)]
struct List {
    selected_side: bool,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scroll: f64,
    entries: Vec<Entry>,
    /// `getSelected`, an index into `entries`.
    selected: Option<usize>,
    /// The list has a focused child (possibly an entry it no longer holds).
    focused: bool,
    /// The pointer's last y while the scrollbar is held (`scrolling`).
    held: Option<f64>,
}
impl List {
    fn new(selected_side: bool, height: i32) -> Self {
        Self {
            selected_side,
            x: 0,
            y: 33,
            width: 200,
            height,
            scroll: 0.0,
            entries: Vec::new(),
            selected: None,
            focused: false,
            held: None,
        }
    }
    fn bottom(&self) -> i32 {
        self.y + self.height
    }
    fn row_left(&self) -> i32 {
        self.x + self.width / 2 - self.row_width() / 2
    }
    fn row_width(&self) -> i32 {
        self.width - 4
    }
    fn content_height(&self) -> i32 {
        self.entries.iter().map(|e| e.height).sum::<i32>() + 4
    }
    fn max_scroll(&self) -> i32 {
        (self.content_height() - self.height).max(0)
    }
    fn scrollable(&self) -> bool {
        self.max_scroll() > 0
    }
    /// `TransferableSelectionList.Entry.getWidth`.
    fn entry_width(&self) -> i32 {
        self.row_width() - if self.scrollable() { 6 } else { 0 }
    }
    fn next_y(&self) -> i32 {
        self.y + 2 - self.scroll as i32 + self.entries.iter().map(|e| e.height).sum::<i32>()
    }
    fn add(&mut self, row: Row, height: i32) {
        let y = self.next_y();
        self.entries.push(Entry { row, y, height });
    }
    fn reposition(&mut self) {
        let mut y = self.y + 2 - self.scroll as i32;
        for e in &mut self.entries {
            e.y = y;
            y += e.height;
        }
    }
    fn set_scroll(&mut self, v: f64) {
        self.scroll = v.clamp(0.0, self.max_scroll() as f64);
        self.reposition();
    }
    fn scroll_to(&mut self, i: usize) {
        let e = &self.entries[i];
        let top = e.y - self.y - 2;
        if top < 0 {
            self.set_scroll(self.scroll + top as f64);
        }
        let e = &self.entries[i];
        let bottom = self.bottom() - e.y - e.height - 2;
        if bottom < 0 {
            self.set_scroll(self.scroll - bottom as f64);
        }
    }
    fn set_selected(&mut self, i: Option<usize>) {
        self.selected = i;
        if let Some(i) = i {
            let e = &self.entries[i];
            let top = e.y + 2 < self.y;
            let bottom = e.y + 2 + e.height - 4 > self.bottom();
            if top || bottom {
                self.scroll_to(i);
            }
        }
    }
    fn update_size(&mut self, width: i32, height: i32, x: i32, y: i32) {
        self.width = width;
        self.height = height;
        self.x = x;
        self.y = y;
        self.reposition();
        if let Some(i) = self.selected {
            self.scroll_to(i);
        }
        self.set_scroll(self.scroll);
    }
    fn is_over(&self, x: f64, y: f64) -> bool {
        x >= self.x as f64
            && y >= self.y as f64
            && x < (self.x + self.width) as f64
            && y < self.bottom() as f64
    }
    /// `getEntryAtPosition`.
    fn entry_at(&self, x: i32, y: i32) -> Option<usize> {
        let (left, w) = (self.row_left(), self.entry_width());
        self.entries
            .iter()
            .position(|e| x >= left && x < left + w && y >= e.y && y < e.y + e.height)
    }
    fn scroll_bar_x(&self) -> i32 {
        self.x + self.width - 6
    }
    fn scroller_height(&self) -> i32 {
        ((self.height * self.height) as f32 / self.content_height() as f32) as i32
    }
    /// `AbstractScrollArea.mouseDragged` while the scrollbar is held.
    fn drag(&mut self, y: f64) {
        let Some(last) = self.held else { return };
        if y < self.y as f64 {
            self.set_scroll(0.0);
        } else if y > self.bottom() as f64 {
            self.set_scroll(self.max_scroll() as f64);
        } else {
            let max = self.max_scroll().max(1) as f64;
            let bar = self.scroller_height().clamp(32, self.height - 8);
            let scale = (max / (self.height - bar) as f64).max(1.0);
            self.set_scroll(self.scroll + (y - last) * scale);
        }
        self.held = Some(y);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Focus {
    None,
    Search,
    List(usize),
    /// Open Pack Folder (0) or Done (1).
    Button(usize),
}

/// The open `ConfirmScreen` for an incompatible pack.
#[derive(Clone, Debug)]
struct Confirm {
    id: String,
    title: Text,
    message: Text,
}

/// What a click on the screen asks the game to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// The Open Pack Folder button.
    OpenFolder,
    /// Import a resource pack file via the platform file picker.
    ImportPack,
    /// Open the built-in Online Catalog on the Resource Packs tab.
    BrowseCatalog,
    /// The Done button (`onClose`: commit).
    Done,
}

/// The pack screen and its state.
#[derive(Clone, Debug)]
pub struct PackScreen {
    pub width: i32,
    pub height: i32,
    pub in_world: bool,
    pub packs: Vec<PackInfo>,
    pub model: SelectionModel,
    search: TextField,
    focus: Focus,
    /// 0: available, 1: selected.
    lists: [List; 2],
    confirm: Option<Confirm>,
    /// The selection changed since the screen opened.
    pub changed: bool,
    /// The packs' icons by their [`icon_texture`].
    icons: HashMap<String, Arc<[u8]>>,
    /// Mobile Ore UI tab: `0` = Active (`lists[1]`), `1` = Available (`lists[0]`).
    mobile_tab: usize,
    /// Last GUI scale seen during [`Self::draw_ore_ui`], used for safe-area layout.
    last_scale: f32,
    /// Pointer y while dragging the mobile Ore UI scrollbar.
    mobile_scroll_held: Option<f64>,
}

#[derive(Clone, Copy, Debug)]
struct MobileLayout {
    header: [f32; 4],
    close_btn: [f32; 4],
    tabs: [f32; 4],
    import_btn: [f32; 4],
    catalog_btn: [f32; 4],
    search: [f32; 4],
    list: [f32; 4],
    open_folder_btn: Option<[f32; 4]>,
    done_btn: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
enum MobilePackBtn {
    Add,
    Remove,
    Up,
    Down,
}

const MOBILE_CARD_H: f32 = 44.0;
const MOBILE_CARD_STEP: f32 = 46.0;

fn tr(key: &str) -> Text {
    Text::translate(key, &[])
}

impl PackScreen {
    /// `PackSelectionScreen.init`: the lists filled, the search box focused.
    pub fn new(
        m: &Measure,
        width: i32,
        height: i32,
        in_world: bool,
        packs: Vec<PackInfo>,
        selected: &[String],
    ) -> Self {
        let model = SelectionModel::new(packs.iter().map(PackInfo::selectable).collect(), selected);
        let mut search = TextField::new(0, 0, 200, 15);
        search.hint = Some(tr("gui.packSelection.search").with_style(&Style {
            color: Some(d::GRAY),
            italic: Some(true),
            ..Style::default()
        }));
        let icons = packs
            .iter()
            .filter_map(|p| Some((icon_texture(&p.id), p.icon.clone()?)))
            .collect();
        let mut s = Self {
            width,
            height,
            in_world,
            packs,
            icons,
            model,
            search,
            focus: Focus::None,
            lists: [List::new(false, height - 66), List::new(true, height - 66)],
            confirm: None,
            changed: false,
            mobile_tab: 0,
            last_scale: 1.0,
            mobile_scroll_held: None,
        };
        s.reposition(m);
        s.populate(None);
        if !ore_ui::mobile_ui_active() {
            s.set_focus(Focus::Search);
        }
        s
    }
    fn active_mobile_side(&self) -> usize {
        if self.mobile_tab == 0 { 1 } else { 0 }
    }
    fn mobile_layout(&self) -> MobileLayout {
        let (w, h) = (self.width as f32, self.height as f32);
        let insets = ore_ui::safe_insets_gui(self.last_scale.max(1.0));
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let header_h = 26.0_f32;
        let tabs_h = 24.0_f32;
        let action_h = 22.0_f32;
        let search_h = 20.0_f32;
        let footer_h = 34.0_f32;
        let pad = 8.0_f32;
        let header = [sx, sy, sw, header_h];
        let close_btn = [sx + sw - 24.0_f32, sy + 2.0_f32, 22.0_f32, 22.0_f32];
        let tabs = [sx, sy + header_h, sw, tabs_h];
        let action_y = sy + header_h + tabs_h + 4.0_f32;
        let inner_w = (sw - pad * 2.0_f32).max(80.0_f32);
        let gap = 6.0_f32;
        let half_w = ((inner_w - gap) * 0.5_f32).floor().max(36.0_f32);
        let import_btn = [sx + pad, action_y, half_w, action_h];
        let catalog_btn = [
            sx + pad + half_w + gap,
            action_y,
            (inner_w - half_w - gap).max(36.0_f32),
            action_h,
        ];
        let search = [sx + pad, action_y + action_h + 4.0_f32, inner_w, search_h];
        let list_y = search[1] + search_h + 4.0_f32;
        let list_h = (sy + sh - footer_h - list_y).max(44.0_f32);
        let list = [sx + pad, list_y, inner_w, list_h];
        let footer_y = sy + sh - footer_h + 6.0_f32;
        let cx = sx + (sw / 2.0_f32).floor();
        let (open_folder_btn, done_btn) = if cfg!(target_os = "android") {
            let bw = (sw - pad * 2.0_f32).clamp(120.0_f32, 200.0_f32).floor();
            (None, [cx - (bw / 2.0_f32).floor(), footer_y, bw, 22.0_f32])
        } else {
            let bw = ((sw - pad * 2.0_f32 - 8.0_f32) / 2.0_f32)
                .clamp(100.0_f32, 150.0_f32)
                .floor();
            (
                Some([cx - bw - 4.0_f32, footer_y, bw, 22.0_f32]),
                [cx + 4.0_f32, footer_y, bw, 22.0_f32],
            )
        };
        MobileLayout {
            header,
            close_btn,
            tabs,
            import_btn,
            catalog_btn,
            search,
            list,
            open_folder_btn,
            done_btn,
        }
    }
    fn mobile_confirm_rects(&self) -> ([f32; 4], [f32; 4], [f32; 4]) {
        let (w, h) = (self.width as f32, self.height as f32);
        let insets = ore_ui::safe_insets_gui(self.last_scale.max(1.0));
        let [sx, sy, sw, sh] = insets.content_rect(w, h);
        let pw = (sw - 24.0).clamp(200.0, 320.0).floor();
        let ph = (sh - 24.0).clamp(112.0, 148.0).floor();
        let px = (sx + (sw - pw) / 2.0).floor();
        let py = (sy + (sh - ph) / 2.0).floor();
        let btn_w = ((pw - 24.0) / 2.0).floor();
        let btn_y = py + ph - 30.0;
        (
            [px, py, pw, ph],
            [px + 8.0, btn_y, btn_w, 22.0],
            [px + pw - 8.0 - btn_w, btn_y, btn_w, 22.0],
        )
    }
    fn mobile_pack_ids(&self, side: usize) -> Vec<String> {
        self.lists[side]
            .entries
            .iter()
            .filter_map(|e| match &e.row {
                Row::Pack(id) => Some(id.clone()),
                Row::Header => None,
            })
            .collect()
    }
    fn mobile_content_height(&self, side: usize) -> f32 {
        let count = self.mobile_pack_ids(side).len();
        if count == 0 {
            0.0
        } else {
            count as f32 * MOBILE_CARD_STEP + 6.0
        }
    }
    fn mobile_max_scroll(&self, side: usize, list_h: f32) -> f64 {
        (self.mobile_content_height(side) - (list_h - 4.0)).max(0.0) as f64
    }
    fn mobile_row_buttons(
        &self,
        side: usize,
        id: &str,
        card_x: f32,
        card_y: f32,
        card_w: f32,
    ) -> Vec<(MobilePackBtn, [f32; 4])> {
        let mut btns = Vec::new();
        if !self.overlay(id) {
            return btns;
        }
        let (sel, unsel, up, down) = self.flags(side, id);
        let by = card_y + ((MOBILE_CARD_H - 24.0) / 2.0).floor();
        let mut rx = card_x + card_w - 6.0;
        if side == 0 {
            if sel {
                rx -= 28.0;
                btns.push((MobilePackBtn::Add, [rx, by, 28.0, 24.0]));
            }
        } else {
            if unsel {
                rx -= 26.0;
                btns.push((MobilePackBtn::Remove, [rx, by, 26.0, 24.0]));
                rx -= 3.0;
            }
            if down {
                rx -= 24.0;
                btns.push((MobilePackBtn::Down, [rx, by, 24.0, 24.0]));
                rx -= 3.0;
            }
            if up {
                rx -= 24.0;
                btns.push((MobilePackBtn::Up, [rx, by, 24.0, 24.0]));
            }
        }
        btns
    }
    fn info(&self, id: &str) -> Option<&PackInfo> {
        self.packs.iter().find(|p| p.id == id)
    }
    /// The header layout: title, drop info and search box, centred.
    fn header(&self, m: &Measure) -> [(i32, i32); 3] {
        let tw = m.width(&tr("resourcePack.title"));
        let dw = m.width(&tr("pack.dropInfo"));
        let col = tw.max(dw).max(200);
        let frame = self.width.max(col);
        let lx = (0.5 * (frame - col) as f32) as i32;
        let cell = |w: i32| lx + (0.5 * (col - w) as f32) as i32;
        [(cell(tw), 4), (cell(dw), 17), (cell(200), 30)]
    }
    /// The footer's two buttons.
    fn footer(&self) -> [(i32, i32); 2] {
        let frame = self.width.max(308);
        let x = (0.5 * (frame - 308) as f32) as i32;
        let y = self.height - 33 + (0.5f32 * 13.0).round() as i32;
        [(x, y), (x + 158, y)]
    }
    /// `repositionElements`.
    fn reposition(&mut self, m: &Measure) {
        let (sx, sy) = self.header(m)[2];
        self.search.x = sx;
        self.search.y = sy;
        let content = self.height - 49 - 33;
        let w = self.width;
        self.lists[0].update_size(200, content, w / 2 - 15 - 200, 49);
        self.lists[1].update_size(200, content, w / 2 + 15, 49);
    }
    /// `AbstractContainerEventHandler.setFocused` on the screen.
    fn set_focus(&mut self, f: Focus) {
        if self.focus == f {
            return;
        }
        match self.focus {
            Focus::Search => self.search.focused = false,
            Focus::List(i) => self.lists[i].focused = false,
            Focus::None | Focus::Button(_) => {}
        }
        if f == Focus::Search {
            self.search.focused = true;
        }
        self.focus = f;
    }
    fn shown(&self, side: usize) -> Vec<String> {
        let value = self.search.value.to_lowercase();
        let blank = self.search.value.trim().is_empty()
            && self.search.value.chars().all(char::is_whitespace);
        let list = if side == 1 {
            &self.model.selected
        } else {
            &self.model.unselected
        };
        list.iter()
            .filter(|p| {
                blank
                    || p.id.to_lowercase().contains(&value)
                    || self.info(&p.id).is_some_and(|i| {
                        i.title.plain().to_lowercase().contains(&value)
                            || i.description.plain().to_lowercase().contains(&value)
                    })
            })
            .map(|p| p.id.clone())
            .collect()
    }
    /// `TransferableSelectionList.updateList`.
    fn update_list(&mut self, side: usize, ids: Vec<String>, transferred: Option<&str>) {
        let l = &mut self.lists[side];
        l.entries.clear();
        l.selected = None;
        l.add(Row::Header, 13);
        l.set_selected(None);
        for id in ids {
            let hit = transferred == Some(id.as_str());
            self.lists[side].add(Row::Pack(id), 36);
            if hit {
                self.set_focus(Focus::List(side));
                let l = &mut self.lists[side];
                l.focused = true;
                let i = l.entries.len() - 1;
                l.set_selected(Some(i));
            }
        }
        let l = &mut self.lists[side];
        l.set_scroll(l.scroll);
    }
    /// `populateLists`: both lists, then again through the search filter.
    fn populate(&mut self, transferred: Option<&str>) {
        let all = |m: &SelectionModel, side: bool| -> Vec<String> {
            (if side { &m.selected } else { &m.unselected })
                .iter()
                .map(|p| p.id.clone())
                .collect()
        };
        self.update_list(1, all(&self.model, true), transferred);
        self.update_list(0, all(&self.model, false), transferred);
        self.filter(transferred);
    }
    /// `updateFilteredEntries`.
    fn filter(&mut self, transferred: Option<&str>) {
        let (sel, avail) = (self.shown(1), self.shown(0));
        self.update_list(1, sel, transferred);
        self.update_list(0, avail, transferred);
    }
    /// The pack's index in its model list.
    fn model_index(&self, side: usize, id: &str) -> Option<usize> {
        let list = if side == 1 {
            &self.model.selected
        } else {
            &self.model.unselected
        };
        list.iter().position(|p| p.id == id)
    }
    fn flags(&self, side: usize, id: &str) -> (bool, bool, bool, bool) {
        let Some(i) = self.model_index(side, id) else {
            return (false, false, false, false);
        };
        let s = side == 1;
        (
            self.model.can_select(s, i),
            self.model.can_unselect(s, i),
            self.model.can_move_up(s, i),
            self.model.can_move_down(s, i),
        )
    }
    fn overlay(&self, id: &str) -> bool {
        self.info(id).is_none_or(|p| !p.fixed || !p.required)
    }

    /// Whether a left click activates a footer or confirmation button.
    /// Pack entries and the search field do not play widget click sounds.
    pub fn button_at(&self, m: &Measure, x: f64, y: f64) -> bool {
        if ore_ui::mobile_ui_active() {
            let (px, py) = (x as f32, y as f32);
            if self.confirm.is_some() {
                let (_, yes, no) = self.mobile_confirm_rects();
                return ore_ui::rect_contains_touch(yes[0], yes[1], yes[2], yes[3], px, py)
                    || ore_ui::rect_contains_touch(no[0], no[1], no[2], no[3], px, py);
            }
            let ml = self.mobile_layout();
            if ore_ui::rect_contains_touch(
                ml.close_btn[0],
                ml.close_btn[1],
                ml.close_btn[2],
                ml.close_btn[3],
                px,
                py,
            ) || ore_ui::rect_contains_touch(
                ml.import_btn[0],
                ml.import_btn[1],
                ml.import_btn[2],
                ml.import_btn[3],
                px,
                py,
            ) || ore_ui::rect_contains_touch(
                ml.catalog_btn[0],
                ml.catalog_btn[1],
                ml.catalog_btn[2],
                ml.catalog_btn[3],
                px,
                py,
            ) || ore_ui::rect_contains_touch(
                ml.done_btn[0],
                ml.done_btn[1],
                ml.done_btn[2],
                ml.done_btn[3],
                px,
                py,
            ) || ml.open_folder_btn.is_some_and(|r| {
                ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], px, py)
            }) || ore_ui::tab_strip_hit(
                ml.tabs[0],
                ml.tabs[1],
                ml.tabs[2],
                ml.tabs[3],
                2,
                px,
                py,
            )
            .is_some()
            {
                return true;
            }
            let side = self.active_mobile_side();
            let [lx, ly, lw, lh] = ml.list;
            if ore_ui::rect_contains(lx, ly, lw, lh, px, py) {
                let ids = self.mobile_pack_ids(side);
                let max_s = self.mobile_max_scroll(side, lh);
                let scroll = self.lists[side].scroll.clamp(0.0, max_s) as f32;
                let scrollable = max_s > 0.0;
                let card_w = (lw - 8.0_f32 - if scrollable { 10.0_f32 } else { 0.0_f32 }).max(40.0_f32);
                for (i, id) in ids.iter().enumerate() {
                    let cy = ly + 4.0 + i as f32 * MOBILE_CARD_STEP - scroll;
                    if cy + MOBILE_CARD_H < ly || cy > ly + lh {
                        continue;
                    }
                    for (_, r) in self.mobile_row_buttons(side, id, lx + 4.0, cy, card_w) {
                        if ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], px, py) {
                            return true;
                        }
                    }
                }
            }
            return false;
        }
        let buttons = if let Some(c) = &self.confirm {
            self.confirm_layout(m, c).2
        } else {
            self.footer()
        };
        buttons.into_iter().enumerate().any(|(i, (bx, by))| {
            if self.confirm.is_none() && i == 0 && cfg!(target_os = "android") {
                return false;
            }
            x >= bx as f64 && y >= by as f64 && x < (bx + 150) as f64 && y < (by + 20) as f64
        })
    }
    /// A left click (`Screen.mouseClicked`).
    pub fn click(&mut self, m: &Measure, x: f64, y: f64) -> Action {
        if ore_ui::mobile_ui_active() {
            return self.mobile_click(m, x, y);
        }
        if self.confirm.is_some() {
            return self.confirm_click(m, x, y);
        }
        if self.search.contains(x, y) {
            self.search.click(m, x, false);
            self.set_focus(Focus::Search);
            return Action::None;
        }
        for side in 0..2 {
            if !self.lists[side].is_over(x, y) {
                continue;
            }
            let l = &self.lists[side];
            let scrolling = l.scrollable()
                && x >= l.scroll_bar_x() as f64
                && x <= (l.scroll_bar_x() + 6) as f64
                && y >= l.y as f64
                && y < l.bottom() as f64;
            // updateScrolling: a press on the scroller holds it.
            if scrolling {
                self.lists[side].held = Some(y);
                self.set_focus(Focus::List(side));
                return Action::None;
            }
            let l = &self.lists[side];
            let hit = l.entry_at(x as i32, y as i32);
            let mut took = false;
            if let Some(i) = hit {
                took = true;
                match l.entries[i].row.clone() {
                    Row::Header => {
                        let l = &mut self.lists[side];
                        l.focused = true;
                        l.set_selected(Some(i));
                    }
                    Row::Pack(id) => {
                        let current = self.entry_click(m, side, i, &id, x as i32, y as i32);
                        if self.lists[side]
                            .entries
                            .iter()
                            .any(|e| e.row == Row::Pack(id.clone()))
                        {
                            let l = &mut self.lists[side];
                            l.focused = true;
                            if current {
                                l.set_selected(Some(i));
                            }
                        }
                    }
                }
            }
            if took {
                self.set_focus(Focus::List(side));
            }
            return Action::None;
        }
        for (i, (bx, by)) in self.footer().into_iter().enumerate() {
            if i == 0 && cfg!(target_os = "android") {
                continue;
            }
            if x >= bx as f64 && y >= by as f64 && x < (bx + 150) as f64 && y < (by + 20) as f64 {
                self.set_focus(Focus::Button(i));
                return if i == 0 {
                    Action::OpenFolder
                } else {
                    Action::Done
                };
            }
        }
        Action::None
    }
    fn mobile_click(&mut self, m: &Measure, x: f64, y: f64) -> Action {
        let (px, py) = (x as f32, y as f32);
        if let Some(c) = self.confirm.clone() {
            let (_, yes, no) = self.mobile_confirm_rects();
            if ore_ui::rect_contains_touch(yes[0], yes[1], yes[2], yes[3], px, py) {
                self.confirm = None;
                self.reposition(m);
                if let Some(index) = self.model_index(0, &c.id) {
                    self.model.activate(false, index, true);
                    self.changed = true;
                    self.populate(Some(&c.id));
                }
            } else if ore_ui::rect_contains_touch(no[0], no[1], no[2], no[3], px, py) {
                self.confirm = None;
                self.reposition(m);
            }
            return Action::None;
        }
        let ml = self.mobile_layout();
        if ore_ui::rect_contains_touch(
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            ml.close_btn[3],
            px,
            py,
        ) {
            return Action::Done;
        }
        if let Some(tab) = ore_ui::tab_strip_hit(
            ml.tabs[0],
            ml.tabs[1],
            ml.tabs[2],
            ml.tabs[3],
            2,
            px,
            py,
        ) {
            self.mobile_tab = tab;
            self.set_focus(Focus::List(self.active_mobile_side()));
            return Action::None;
        }
        if ore_ui::rect_contains_touch(
            ml.import_btn[0],
            ml.import_btn[1],
            ml.import_btn[2],
            ml.import_btn[3],
            px,
            py,
        ) {
            self.set_focus(Focus::None);
            return Action::ImportPack;
        }
        if ore_ui::rect_contains_touch(
            ml.catalog_btn[0],
            ml.catalog_btn[1],
            ml.catalog_btn[2],
            ml.catalog_btn[3],
            px,
            py,
        ) {
            self.set_focus(Focus::None);
            return Action::BrowseCatalog;
        }
        let show_clear = self.focus == Focus::Search || !self.search.value.is_empty();
        if show_clear
            && ore_ui::search_clear_hit(
                ml.search[0],
                ml.search[1],
                ml.search[2],
                ml.search[3],
                px,
                py,
            )
        {
            self.search.set_value(m, "");
            self.set_focus(Focus::None);
            self.filter(None);
            self.lists[0].scroll = 0.0;
            self.lists[1].scroll = 0.0;
            return Action::None;
        }
        if ore_ui::rect_contains_touch(
            ml.search[0],
            ml.search[1],
            ml.search[2],
            ml.search[3],
            px,
            py,
        ) {
            self.search.x = ml.search[0] as i32;
            self.search.y = ml.search[1] as i32;
            self.search.width = ml.search[2] as i32;
            self.search.height = ml.search[3] as i32;
            self.search.click(m, x, false);
            self.set_focus(Focus::Search);
            return Action::None;
        }
        if self.focus == Focus::Search {
            self.set_focus(Focus::None);
        }
        if let Some(r) = ml.open_folder_btn
            && ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], px, py)
        {
            self.set_focus(Focus::Button(0));
            return Action::OpenFolder;
        }
        if ore_ui::rect_contains_touch(
            ml.done_btn[0],
            ml.done_btn[1],
            ml.done_btn[2],
            ml.done_btn[3],
            px,
            py,
        ) {
            self.set_focus(Focus::Button(1));
            return Action::Done;
        }
        let side = self.active_mobile_side();
        let [lx, ly, lw, lh] = ml.list;
        if ore_ui::rect_contains(lx, ly, lw, lh, px, py) {
            let max_s = self.mobile_max_scroll(side, lh);
            let scrollable = max_s > 0.0;
            if scrollable && px >= lx + lw - 10.0_f32 {
                self.mobile_scroll_held = Some(y);
                return Action::None;
            }
            let scroll = self.lists[side].scroll.clamp(0.0, max_s) as f32;
            let card_w = (lw - 8.0_f32 - if scrollable { 10.0_f32 } else { 0.0_f32 }).max(40.0_f32);
            let ids = self.mobile_pack_ids(side);
            for (i, id) in ids.iter().enumerate() {
                let cy = ly + 4.0 + i as f32 * MOBILE_CARD_STEP - scroll;
                if cy + MOBILE_CARD_H < ly || cy > ly + lh {
                    continue;
                }
                for (btn, r) in self.mobile_row_buttons(side, id, lx + 4.0, cy, card_w) {
                    if !ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], px, py) {
                        continue;
                    }
                    let Some(index) = self.model_index(side, id) else {
                        return Action::None;
                    };
                    match btn {
                        MobilePackBtn::Add => {
                            if self
                                .info(id)
                                .is_some_and(|p| p.compat != Compat::Compatible)
                            {
                                self.open_confirm(id);
                                return Action::None;
                            }
                            self.model.activate(false, index, true);
                        }
                        MobilePackBtn::Remove => {
                            self.model.activate(true, index, false);
                        }
                        MobilePackBtn::Up => {
                            self.model.move_by(true, index, true);
                        }
                        MobilePackBtn::Down => {
                            self.model.move_by(true, index, false);
                        }
                    }
                    self.changed = true;
                    self.populate(Some(id));
                    return Action::None;
                }
            }
        }
        Action::None
    }
    /// `PackEntry.mouseClicked`; true when the entry clicked is still the
    /// list's own (nothing was repopulated).
    fn entry_click(
        &mut self,
        m: &Measure,
        side: usize,
        i: usize,
        id: &str,
        x: i32,
        y: i32,
    ) -> bool {
        if !self.overlay(id) {
            return true;
        }
        let e = &self.lists[side].entries[i];
        let (cx, cy) = (self.lists[side].row_left() + 2, e.y + 2);
        let (rx, ry) = (x - cx, y - cy);
        let (sel, unsel, up, down) = self.flags(side, id);
        let icon = (0..32).contains(&rx) && (0..32).contains(&ry);
        let left = (0..16).contains(&rx) && (0..32).contains(&ry);
        let top_right = (16..32).contains(&rx) && (0..16).contains(&ry);
        let bottom_right = (16..32).contains(&rx) && (16..32).contains(&ry);
        let index = self.model_index(side, id).unwrap_or(0);
        let s = side == 1;
        if sel && icon {
            if self
                .info(id)
                .is_some_and(|p| p.compat != Compat::Compatible)
            {
                self.open_confirm(id);
                return true;
            }
            self.model.activate(s, index, true);
        } else if unsel && left {
            self.model.activate(s, index, false);
        } else if up && top_right {
            self.model.move_by(s, index, true);
        } else if down && bottom_right {
            self.model.move_by(s, index, false);
        } else {
            return true;
        }
        self.changed = true;
        self.populate(Some(id));
        let _ = m;
        false
    }
    /// `handlePackSelection` of an incompatible pack: the ConfirmScreen
    /// (the pack screen loses its focus as `Gui.setScreen` clears it).
    fn open_confirm(&mut self, id: &str) {
        let compat = self.info(id).map_or(Compat::Unknown, |p| p.compat);
        self.set_focus(Focus::None);
        for l in &mut self.lists {
            l.focused = false;
        }
        self.confirm = Some(Confirm {
            id: id.to_owned(),
            title: tr("pack.incompatible.confirm.title"),
            message: tr(&format!("pack.incompatible.confirm.{}", compat.key())),
        });
    }
    /// The ConfirmScreen's layout: title, message lines and the two buttons.
    fn confirm_layout(
        &self,
        m: &Measure,
        c: &Confirm,
    ) -> ((i32, i32), (Vec<(Text, i32)>, i32, i32), [(i32, i32); 2]) {
        let max = self.width - 50;
        let lines = d::label_lines(m, &c.message, max, 15, &Style::default());
        let mw = d::label_width(&lines, max);
        let mh = lines.len() as i32 * 9;
        let tw = m.width(&c.title);
        let col = tw.max(mw).max(304);
        let total = 9 + 8 + mh + 8 + 36;
        let lx = (0.5 * (self.width - col) as f32) as i32;
        let ly = (0.5 * (self.height - total) as f32) as i32;
        let cell = |w: i32| lx + (0.5 * (col - w) as f32) as i32;
        let by = ly + 9 + 8 + mh + 8 + 16;
        let bx = cell(304);
        (
            (cell(tw), ly),
            (lines, cell(mw), ly + 17),
            [(bx, by), (bx + 154, by)],
        )
    }
    fn confirm_click(&mut self, m: &Measure, x: f64, y: f64) -> Action {
        let Some(c) = self.confirm.clone() else {
            return Action::None;
        };
        let (_, _, buttons) = self.confirm_layout(m, &c);
        for (i, (bx, by)) in buttons.into_iter().enumerate() {
            if x >= bx as f64 && y >= by as f64 && x < (bx + 150) as f64 && y < (by + 20) as f64 {
                // The callback: back to the pack screen (repositioned), then select.
                self.confirm = None;
                self.reposition(m);
                if i == 0
                    && let Some(index) = self.model_index(0, &c.id)
                {
                    self.model.activate(false, index, true);
                    self.changed = true;
                    self.populate(Some(&c.id));
                }
                return Action::None;
            }
        }
        Action::None
    }
    /// The focus, the lists' rows, scroll and selection (for debugging).
    pub fn debug(&self) -> String {
        format!(
            "{:?} {:?}",
            self.focus,
            self.lists
                .iter()
                .map(|l| (
                    l.scroll,
                    l.selected,
                    l.focused,
                    l.entries.iter().map(|e| e.y).collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
        )
    }
    /// Whether the confirmation screen is shown.
    pub fn confirming(&self) -> bool {
        self.confirm.is_some()
    }
    /// Escape on the confirmation screen answers no.
    pub fn cancel_confirm(&mut self, m: &Measure) -> bool {
        if self.confirm.take().is_some() {
            self.reposition(m);
            return true;
        }
        false
    }
    /// The mouse wheel (`AbstractScrollArea.mouseScrolled`).
    /// The pointer moved with the button held: a held scrollbar follows it.
    pub fn drag(&mut self, y: f64) {
        if ore_ui::mobile_ui_active() {
            if let Some(last) = self.mobile_scroll_held {
                let side = self.active_mobile_side();
                let ml = self.mobile_layout();
                let [_, ly, _, lh] = ml.list;
                let max_s = self.mobile_max_scroll(side, lh);
                let content = self.mobile_content_height(side);
                if let Some((_, thumb)) =
                    crate::ui::scrollbar_thumb(ly + 2.0, ly + lh - 2.0, content, self.lists[side].scroll as f32)
                {
                    let track = ((lh - 4.0) - thumb).max(1.0) as f64;
                    let next = (self.lists[side].scroll + (y - last) * max_s / track)
                        .clamp(0.0, max_s);
                    self.lists[side].scroll = next;
                }
                self.mobile_scroll_held = Some(y);
            }
            return;
        }
        for l in &mut self.lists {
            l.drag(y);
        }
    }
    /// `onRelease`.
    pub fn release(&mut self) {
        self.mobile_scroll_held = None;
        for l in &mut self.lists {
            l.held = None;
        }
    }
    pub fn scroll(&mut self, x: f64, y: f64, amount: f64) {
        if self.confirm.is_some() {
            return;
        }
        if ore_ui::mobile_ui_active() {
            let side = self.active_mobile_side();
            let ml = self.mobile_layout();
            let [lx, ly, lw, lh] = ml.list;
            if ore_ui::rect_contains(lx, ly, lw, lh, x as f32, y as f32) {
                let max_s = self.mobile_max_scroll(side, lh);
                self.lists[side].scroll = (self.lists[side].scroll - amount * 30.0).clamp(0.0, max_s);
            }
            return;
        }
        if self.search.contains(x, y) {
            return;
        }
        for l in &mut self.lists {
            if l.is_over(x, y) {
                l.set_scroll(l.scroll - amount * 18.0);
                return;
            }
        }
    }
    /// Typed text, when the search box has the focus.
    pub fn type_text(&mut self, m: &Measure, s: &str) {
        if self.confirm.is_none() && self.focus == Focus::Search && self.search.insert_text(m, s) {
            self.filter(None);
        }
    }
    /// Ctrl+A/C/V/X in the search box; false when it does not have the focus.
    pub fn shortcut(
        &mut self,
        m: &Measure,
        shortcut: crate::clipboard::EditShortcut,
        clipboard: &mut dyn crate::clipboard::Clipboard,
    ) -> bool {
        if !self.search_focused() {
            return false;
        }
        if self.search.shortcut(m, shortcut, clipboard) {
            self.filter(None);
        }
        true
    }
    /// Backspace in the search box.
    pub fn erase(&mut self, m: &Measure, count: isize) {
        if self.confirm.is_none()
            && self.focus == Focus::Search
            && self.search.delete_chars(m, -count)
        {
            self.filter(None);
        }
    }
    pub fn search_focused(&self) -> bool {
        self.confirm.is_none() && self.focus == Focus::Search
    }
    /// Resize (`Screen.init` on a new size: `repositionElements`).
    pub fn resize(&mut self, m: &Measure, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.reposition(m);
    }
    /// `PackSelectionModel.commit`: the selection as options.txt stores it.
    pub fn commit(&self) -> Vec<String> {
        self.model.commit()
    }
    /// Points the icon blits of `draws` at the atlas's pack icon slots and
    /// writes the icons into them, one slot per icon drawn (vanilla registers a
    /// texture per pack). Icons past the last slot keep `unknown_pack`.
    pub fn bind_icons(&self, draws: &mut [Draw], atlas: &HudAtlas, patches: &mut Vec<Patch>) {
        let mut slots = 0..PACK_ICON_SLOTS;
        for draw in draws {
            let Draw::Blit { texture, .. } = draw else {
                continue;
            };
            let Some(icon) = self.icons.get(texture.as_str()) else {
                continue;
            };
            let Some(slot) = slots.next() else {
                return;
            };
            let sprite = format!("horizon/pack-icon{slot}");
            let Some(rect) = atlas.sprites.get(&sprite) else {
                return;
            };
            patches.push(Patch {
                x: (rect.u0 * atlas.width as f32).round() as u32,
                y: (rect.v0 * atlas.height as f32).round() as u32,
                width: PACK_ICON_SIZE,
                height: PACK_ICON_SIZE,
                rgba: icon.to_vec(),
            });
            *texture = sprite;
        }
    }

    /// The shown screen's calls (`Screen.extractRenderState`); `blink_ms`
    /// is the time since the search box took the focus.
    pub fn draw(&self, m: &Measure, mouse: (i32, i32), blink_ms: u64) -> Vec<Draw> {
        let mut out = Vec::new();
        if let Some(c) = &self.confirm {
            let ((tx, ty), (lines, mx, my), buttons) = self.confirm_layout(m, c);
            d::string_widget(&mut out, m, &c.title, tx, ty, 0);
            d::label(&mut out, &lines, mx, my, self.width - 50, true);
            for ((bx, by), key) in buttons.into_iter().zip(["gui.yes", "gui.no"]) {
                let hover = d::inside(mouse, bx, by, 150, 20);
                crate::widgets::widget_cursor(hover, true);
                d::button(&mut out, m, &tr(key), bx, by, 150, 20, true, hover);
            }
            return out;
        }
        let [(tx, ty), (dx, dy), _] = self.header(m);
        d::string_widget(&mut out, m, &tr("resourcePack.title"), tx, ty, 0);
        d::string_widget(
            &mut out,
            m,
            &tr("pack.dropInfo").with_color(d::GRAY),
            dx,
            dy,
            0,
        );
        self.search.draw(&mut out, m, blink_ms, None);
        for side in 0..2 {
            self.draw_list(&mut out, m, side, mouse);
        }
        for (i, (bx, by)) in self.footer().into_iter().enumerate() {
            if i == 0 && cfg!(target_os = "android") {
                continue;
            }
            let hover = d::inside(mouse, bx, by, 150, 20);
            let label = tr(if i == 0 {
                "pack.openFolder"
            } else {
                "gui.done"
            });
            // The cursor follows the mouse; the highlight also keyboard focus.
            crate::widgets::widget_cursor(hover, true);
            d::button(
                &mut out,
                m,
                &label,
                bx,
                by,
                150,
                20,
                true,
                hover || self.focus == Focus::Button(i),
            );
            if i == 0 && hover {
                d::tooltip(&mut out, m, &tr("pack.folderInfo"), mouse);
            }
        }
        out
    }

    /// Mobile Bedrock Ore UI tabbed pack selector (`Active` / `Available` tabs,
    /// large `+`/`-`/`^`/`v` touch buttons, `Open Pack Folder` hidden on Android).
    pub fn draw_ore_ui(
        &mut self,
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        cursor: (f32, f32),
        blink_ms: u64,
    ) {
        self.last_scale = batch.scale.max(1.0);
        ore_ui::screen_backdrop(batch, atlas, self.in_world);

        if let Some(c) = self.confirm.clone() {
            let (panel, yes, no) = self.mobile_confirm_rects();
            ore_ui::panel(batch, atlas, panel[0], panel[1], panel[2], panel[3], true);
            ore_ui::header_bar_text(batch, atlas, panel[0], panel[1], panel[2], 24.0, &c.title, true);
            let lines = atlas.font.split(&c.message, (panel[2] - 20.0).max(40.0));
            let fg = ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY);
            let mut ty = panel[1] + 34.0;
            for line in lines.iter().take(4) {
                let lw = atlas.font.width_text(line);
                let lx = panel[0] + ((panel[2] - lw) / 2.0).floor();
                batch.text_styled(atlas, line, lx, ty, fg, true);
                ty += 11.0;
            }
            let yes_hover = ore_ui::rect_contains_touch(yes[0], yes[1], yes[2], yes[3], cursor.0, cursor.1);
            let no_hover = ore_ui::rect_contains_touch(no[0], no[1], no[2], no[3], cursor.0, cursor.1);
            ore_ui::button_text(
                batch,
                atlas,
                yes[0],
                yes[1],
                yes[2],
                yes[3],
                &tr("gui.yes"),
                ore_ui::ButtonVariant::Primary,
                true,
                yes_hover,
                false,
            );
            ore_ui::button_text(
                batch,
                atlas,
                no[0],
                no[1],
                no[2],
                no[3],
                &tr("gui.no"),
                ore_ui::ButtonVariant::Secondary,
                true,
                no_hover,
                false,
            );
            return;
        }

        let ml = self.mobile_layout();
        ore_ui::header_bar_text(
            batch,
            atlas,
            ml.header[0],
            ml.header[1],
            ml.header[2],
            ml.header[3],
            &tr("resourcePack.title"),
            true,
        );
        let close_hover = ore_ui::rect_contains_touch(
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            ml.close_btn[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::close_button(
            batch,
            atlas,
            ml.close_btn[0],
            ml.close_btn[1],
            ml.close_btn[2],
            close_hover,
            false,
        );

        let active_count = self.mobile_pack_ids(1).len();
        let avail_count = self.mobile_pack_ids(0).len();
        let active_label = format!("Active ({active_count})");
        let avail_label = format!("Available ({avail_count})");
        let tab_labels = [active_label.as_str(), avail_label.as_str()];
        let hovered_tab = ore_ui::tab_strip_hit(
            ml.tabs[0],
            ml.tabs[1],
            ml.tabs[2],
            ml.tabs[3],
            2,
            cursor.0,
            cursor.1,
        );
        ore_ui::tab_strip(
            batch,
            atlas,
            ml.tabs[0],
            ml.tabs[1],
            ml.tabs[2],
            ml.tabs[3],
            &tab_labels,
            self.mobile_tab.min(1),
            hovered_tab,
        );

        let import_hover = ore_ui::rect_contains_touch(
            ml.import_btn[0],
            ml.import_btn[1],
            ml.import_btn[2],
            ml.import_btn[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::button(
            batch,
            atlas,
            ml.import_btn[0],
            ml.import_btn[1],
            ml.import_btn[2],
            ml.import_btn[3],
            "Import File",
            ore_ui::ButtonVariant::Secondary,
            true,
            import_hover,
            false,
        );
        let catalog_hover = ore_ui::rect_contains_touch(
            ml.catalog_btn[0],
            ml.catalog_btn[1],
            ml.catalog_btn[2],
            ml.catalog_btn[3],
            cursor.0,
            cursor.1,
        );
        ore_ui::button(
            batch,
            atlas,
            ml.catalog_btn[0],
            ml.catalog_btn[1],
            ml.catalog_btn[2],
            ml.catalog_btn[3],
            "Online Catalog",
            ore_ui::ButtonVariant::Primary,
            true,
            catalog_hover,
            false,
        );

        // Search input near the top (stays well clear of the soft keyboard).
        let search_focused = self.focus == Focus::Search;
        let show_cursor = search_focused && (blink_ms / 500) % 2 == 0;
        let shown_search = if show_cursor {
            format!("{}|", self.search.value)
        } else {
            self.search.value.clone()
        };
        let placeholder = tr("gui.packSelection.search").plain();
        ore_ui::text_field(
            batch,
            atlas,
            ml.search[0],
            ml.search[1],
            ml.search[2],
            ml.search[3],
            &shown_search,
            &placeholder,
            search_focused,
            true,
        );
        if search_focused || !self.search.value.is_empty() {
            let ch = ore_ui::search_clear_hit(
                ml.search[0],
                ml.search[1],
                ml.search[2],
                ml.search[3],
                cursor.0,
                cursor.1,
            );
            ore_ui::draw_search_clear(
                batch,
                atlas,
                ml.search[0],
                ml.search[1],
                ml.search[2],
                ml.search[3],
                ch,
            );
        }

        let [lx, ly, lw, lh] = ml.list;
        ore_ui::inset_well(batch, atlas, lx, ly, lw, lh);

        let side = self.active_mobile_side();
        let ids = self.mobile_pack_ids(side);
        let max_s = self.mobile_max_scroll(side, lh);
        let scroll = self.lists[side].scroll.clamp(0.0, max_s);
        self.lists[side].scroll = scroll;
        let scroll_f = scroll as f32;
        let scrollable = max_s > 0.0;
        let card_x = lx + 4.0_f32;
        let card_w = (lw - 8.0_f32 - if scrollable { 10.0_f32 } else { 0.0_f32 }).max(40.0_f32);

        let list_start = batch.vertices.len();
        if ids.is_empty() {
            let empty_msg = if side == 1 {
                "No active resource packs"
            } else {
                "No available resource packs"
            };
            let tw = HudBatch::text_width(atlas, empty_msg);
            batch.text(
                atlas,
                empty_msg,
                lx + ((lw - tw) / 2.0).floor(),
                ly + ((lh - 8.0) / 2.0).floor(),
                ore_ui::argb_to_abgr(ore_ui::TEXT_MUTED),
                true,
            );
        } else {
            let mut icon_slots = 0..PACK_ICON_SLOTS;
            for (i, id) in ids.iter().enumerate() {
                let card_y = ly + 4.0 + i as f32 * MOBILE_CARD_STEP - scroll_f;
                if card_y + MOBILE_CARD_H < ly || card_y > ly + lh {
                    continue;
                }
                let Some(p) = self.info(id).cloned() else {
                    continue;
                };
                let card_hover = ore_ui::rect_contains(card_x, card_y, card_w, MOBILE_CARD_H, cursor.0, cursor.1)
                    && ore_ui::rect_contains(lx, ly, lw, lh, cursor.0, cursor.1);
                ore_ui::card(
                    batch,
                    atlas,
                    card_x,
                    card_y,
                    card_w,
                    MOBILE_CARD_H,
                    side == 1,
                    card_hover,
                );
                if p.compat != Compat::Compatible {
                    ore_ui::border_2px(
                        batch,
                        atlas,
                        card_x,
                        card_y,
                        card_w,
                        MOBILE_CARD_H,
                        ore_ui::BTN_DANGER,
                    );
                }

                // Pack icon (32x32)
                let (ix, iy) = (card_x + 6.0, card_y + 6.0);
                let mut sprite_name = "misc/unknown_pack".to_owned();
                if let Some(rgba) = &p.icon
                    && let Some(slot) = icon_slots.next()
                {
                    let candidate = format!("horizon/pack-icon{slot}");
                    if let Some(rect) = atlas.sprites.get(&candidate) {
                        batch.patches.push(Patch {
                            x: (rect.u0 * atlas.width as f32).round() as u32,
                            y: (rect.v0 * atlas.height as f32).round() as u32,
                            width: PACK_ICON_SIZE,
                            height: PACK_ICON_SIZE,
                            rgba: rgba.to_vec(),
                        });
                        sprite_name = candidate;
                    }
                }
                batch.sprite_scaled(atlas, &sprite_name, ix, iy, 32.0, 32.0, u32::MAX);

                // Action buttons on right
                let row_btns = self.mobile_row_buttons(side, id, card_x, card_y, card_w);
                let mut text_right = card_x + card_w - 8.0;
                for (kind, r) in &row_btns {
                    text_right = text_right.min(r[0] - 6.0);
                    let bh = ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], cursor.0, cursor.1)
                        && ore_ui::rect_contains(lx, ly, lw, lh, cursor.0, cursor.1);
                    let (glyph, a11y, variant) = match kind {
                        MobilePackBtn::Add => ("+", "Add Pack", ore_ui::ButtonVariant::Primary),
                        MobilePackBtn::Remove => ("-", "Remove Pack", ore_ui::ButtonVariant::Danger),
                        MobilePackBtn::Up => ("^", "Move Pack Up", ore_ui::ButtonVariant::Secondary),
                        MobilePackBtn::Down => ("v", "Move Pack Down", ore_ui::ButtonVariant::Secondary),
                    };
                    ore_ui::icon_button_glyph(
                        batch, atlas, r[0], r[1], r[2], r[3], glyph, a11y, variant, true, bh, false,
                    );
                }
                if row_btns.is_empty() && p.required {
                    let tag = "Built-in";
                    let tw = HudBatch::text_width(atlas, tag);
                    let tx = card_x + card_w - 8.0 - tw;
                    text_right = text_right.min(tx - 6.0);
                    batch.text(
                        atlas,
                        tag,
                        tx,
                        card_y + 18.0,
                        ore_ui::argb_to_abgr(ore_ui::TEXT_MUTED),
                        true,
                    );
                }

                // Pack title & 2-line description
                let text_x = card_x + 44.0;
                let max_text_w = (text_right - text_x).max(20.0);
                let title_col = if p.compat != Compat::Compatible {
                    ore_ui::argb_to_abgr(ore_ui::TEXT_WARNING)
                } else {
                    ore_ui::argb_to_abgr(ore_ui::TEXT_PRIMARY)
                };
                let title_lines = atlas.font.split(&p.title, max_text_w);
                if let Some(first) = title_lines.first() {
                    batch.text_styled(atlas, first, text_x, card_y + 6.0, title_col, true);
                }
                let (desc_text, _) = if p.compat != Compat::Compatible {
                    (
                        tr(&format!("pack.incompatible.{}", p.compat.key())),
                        Style::default(),
                    )
                } else {
                    p.extended_description()
                };
                let desc_col = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
                for (li, line) in atlas.font.split(&desc_text, max_text_w).iter().take(2).enumerate() {
                    batch.text_styled(
                        atlas,
                        line,
                        text_x,
                        card_y + 18.0 + li as f32 * 10.0,
                        desc_col,
                        true,
                    );
                }
            }
        }
        batch.clip_since(list_start, lx + 2.0, ly + 2.0, lx + lw - 2.0, ly + lh - 2.0);

        if scrollable {
            ore_ui::scrollbar(
                batch,
                atlas,
                lx + lw - 8.0,
                ly + 3.0,
                ly + lh - 3.0,
                self.mobile_content_height(side),
                scroll_f,
                5.0,
            );
        }

        if let Some(r) = ml.open_folder_btn {
            let hover = ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], cursor.0, cursor.1);
            ore_ui::button_text(
                batch,
                atlas,
                r[0],
                r[1],
                r[2],
                r[3],
                &tr("pack.openFolder"),
                ore_ui::ButtonVariant::Secondary,
                true,
                hover,
                false,
            );
        }
        let done = ml.done_btn;
        let done_hover = ore_ui::rect_contains_touch(done[0], done[1], done[2], done[3], cursor.0, cursor.1);
        ore_ui::button_text(
            batch,
            atlas,
            done[0],
            done[1],
            done[2],
            done[3],
            &tr("gui.done"),
            ore_ui::ButtonVariant::Primary,
            true,
            done_hover,
            false,
        );
    }
    fn draw_list(&self, out: &mut Vec<Draw>, m: &Measure, side: usize, mouse: (i32, i32)) {
        let l = &self.lists[side];
        let hovered = if l.is_over(mouse.0 as f64, mouse.1 as f64) {
            l.entry_at(mouse.0, mouse.1)
        } else {
            None
        };
        let prefix = if self.in_world { "inworld_" } else { "" };
        let right = l.x + l.width;
        d::blit(
            out,
            &format!("textures/gui/{prefix}menu_list_background.png"),
            l.x,
            l.y,
            (right as f32, (l.bottom() + l.scroll as i32) as f32),
            l.width,
            l.height,
            [32, 32],
        );
        out.push(Draw::Scissor {
            x0: l.x.clamp(0, self.width),
            y0: l.y.clamp(0, self.height),
            x1: right.clamp(0, self.width),
            y1: l.bottom().clamp(0, self.height),
        });
        let (left, w) = (l.row_left(), l.entry_width());
        let narrow = if l.scrollable() { 6 } else { 0 };
        for (i, e) in l.entries.iter().enumerate() {
            if e.y + e.height < l.y || e.y > l.bottom() {
                continue;
            }
            if l.selected == Some(i) {
                let color = if l.focused { -1 } else { -8355712 };
                d::fill(out, left, e.y, left + w, e.y + e.height, color);
                d::fill(
                    out,
                    left + 1,
                    e.y + 1,
                    left + w - 1,
                    e.y + e.height - 1,
                    -16777216,
                );
            }
            let (cx, cy) = (left + 2, e.y + 2);
            match &e.row {
                Row::Header => {
                    let key = if l.selected_side {
                        "pack.selected.title"
                    } else {
                        "pack.available.title"
                    };
                    let t = tr(key).with_style(&Style {
                        underlined: Some(true),
                        bold: Some(true),
                        ..Style::default()
                    });
                    let tw = m.width(&t);
                    d::text(
                        out,
                        t,
                        left + w / 2 - tw / 2,
                        cy + (e.height - 4) / 2 - 4,
                        -1,
                        true,
                    );
                }
                Row::Pack(id) => {
                    let Some(p) = self.info(id) else { continue };
                    if p.compat != Compat::Compatible {
                        d::fill(
                            out,
                            cx - 1,
                            cy - 1,
                            cx + w - 4 + 1,
                            cy + e.height - 4 + 1,
                            -8978432,
                        );
                    }
                    let icon = if p.icon.is_some() {
                        icon_texture(id)
                    } else {
                        "textures/misc/unknown_pack.png".into()
                    };
                    d::blit(out, &icon, cx, cy, (0.0, 0.0), 32, 32, [32, 32]);
                    let (mut name, (mut desc, mut desc_style)) =
                        (p.title.clone(), p.extended_description());
                    let focus_hover = l.selected == Some(i) && l.focused;
                    if self.overlay(id) && (hovered == Some(i) || focus_hover) {
                        d::fill(out, cx, cy, cx + 32, cy + 32, -1601138544);
                        let (rx, ry) = (mouse.0 - cx, mouse.1 - cy);
                        if p.compat != Compat::Compatible {
                            name = tr("pack.incompatible");
                            desc = tr(&format!("pack.incompatible.{}", p.compat.key()))
                                .with_color(d::GRAY);
                            desc_style = Style::color(d::GRAY);
                        }
                        let (sel, unsel, up, down) = self.flags(side, id);
                        let quarter = |x0: i32, x1: i32, y0: i32, y1: i32| {
                            (x0..x1).contains(&rx) && (y0..y1).contains(&ry)
                        };
                        let mut arrow = |name: &str, on: bool| {
                            let s = if on {
                                format!("transferable_list/{name}_highlighted")
                            } else {
                                format!("transferable_list/{name}")
                            };
                            d::sprite(out, &s, cx, cy, 32, 32);
                        };
                        if sel {
                            arrow("select", quarter(0, 32, 0, 32));
                        } else {
                            if unsel {
                                arrow("unselect", quarter(0, 16, 0, 32));
                            }
                            if up {
                                arrow("move_up", quarter(16, 32, 0, 16));
                            }
                            if down {
                                arrow("move_down", quarter(16, 32, 16, 32));
                            }
                        }
                    }
                    let max = 157 - narrow;
                    d::string_widget(out, m, &name, cx + 34, cy + 1, max);
                    let lines = d::label_lines(m, &desc, max, 2, &desc_style);
                    d::label(out, &lines, cx + 34, cy + 12, max, false);
                }
            }
        }
        out.push(Draw::NoScissor);
        d::blit(
            out,
            &format!("textures/gui/{prefix}header_separator.png"),
            l.x,
            l.y - 2,
            (0.0, 0.0),
            l.width,
            2,
            [32, 2],
        );
        d::blit(
            out,
            &format!("textures/gui/{prefix}footer_separator.png"),
            l.x,
            l.bottom(),
            (0.0, 0.0),
            l.width,
            2,
            [32, 2],
        );
        if l.scrollable() {
            let sh = l.scroller_height().clamp(32, l.height - 8);
            let sy = (l.scroll as i32 * (l.height - sh) / l.max_scroll() + l.y).max(l.y);
            d::sprite(
                out,
                "widget/scroller_background",
                l.scroll_bar_x(),
                l.y,
                6,
                l.height,
            );
            d::sprite(out, "widget/scroller", l.scroll_bar_x(), sy, 6, sh);
        }
    }
}

#[cfg(test)]
mod icon_tests {
    use super::*;

    fn png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(rgba)
            .unwrap();
        out
    }
    fn pack(id: &str, icon: Option<Arc<[u8]>>) -> PackInfo {
        PackInfo {
            id: id.into(),
            title: Text::literal(id),
            description: Text::literal(""),
            description_style: Style::default(),
            source: Source::BuiltIn,
            compat: Compat::Compatible,
            icon,
            required: false,
            position: Position::Top,
            fixed: false,
        }
    }

    /// Any size stretches over the whole square, nearest texels, as the
    /// icon texture is sampled into its 32x32 blit.
    #[test]
    fn icons_stretch_to_the_slot_by_nearest_texels() {
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 128]);
        let icon = load_icon(&png(2, 1, &[red, blue].concat())).unwrap();
        let side = PACK_ICON_SIZE as usize;
        assert_eq!(icon.len(), side * side * 4);
        let at = |x: usize, y: usize| &icon[(y * side + x) * 4..][..4];
        assert_eq!((at(0, 0), at(side / 2 - 1, side - 1)), (&red[..], &red[..]));
        assert_eq!(
            (at(side / 2, 0), at(side - 1, side - 1)),
            (&blue[..], &blue[..])
        );
        assert!(load_icon(b"not a png").is_none());
    }

    /// Programmer Art and High Contrast draw their own `pack.png`; a pack
    /// without one keeps `unknown_pack`.
    #[test]
    fn drawn_icons_take_atlas_slots() {
        let atlas =
            crate::hud::HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets"))
                .unwrap();
        let m = Measure(&atlas.font);
        let dirt = load_icon(&png(1, 1, &[134, 96, 67, 255])).unwrap();
        let contrast = load_icon(&png(1, 1, &[0, 0, 0, 255])).unwrap();
        let packs = vec![
            pack("programmer_art", Some(dirt.clone())),
            pack("high_contrast", Some(contrast.clone())),
            pack("file/Iconless", None),
        ];
        let screen = PackScreen::new(&m, 480, 320, false, packs, &[]);
        let mut draws = screen.draw(&m, (0, 0), 0);
        let mut patches = Vec::new();
        screen.bind_icons(&mut draws, &atlas, &mut patches);
        let icons: Vec<&str> = draws
            .iter()
            .filter_map(|d| match d {
                Draw::Blit { texture, .. } if texture.contains("pack") => Some(texture.as_str()),
                _ => None,
            })
            .collect();
        // The list shows them sorted by id.
        assert_eq!(
            icons,
            [
                "textures/misc/unknown_pack.png",
                "horizon/pack-icon0",
                "horizon/pack-icon1"
            ]
        );
        assert_eq!(patches.len(), 2);
        for (i, (patch, icon)) in patches.iter().zip([&contrast, &dirt]).enumerate() {
            let rect = atlas.sprites[&format!("horizon/pack-icon{i}")];
            assert_eq!(
                (patch.x, patch.y, patch.width, patch.height),
                (
                    (rect.u0 * atlas.width as f32).round() as u32,
                    (rect.v0 * atlas.height as f32).round() as u32,
                    PACK_ICON_SIZE,
                    PACK_ICON_SIZE
                )
            );
            assert_eq!(&patch.rgba[..], &icon[..]);
        }
    }
}

#[cfg(test)]
mod click_sound_tests {
    use super::*;

    #[test]
    fn only_footer_and_confirmation_buttons_request_a_click_sound() {
        let atlas =
            crate::hud::HudAtlas::build(std::path::Path::new("/nonexistent/horizon-test-assets"))
                .unwrap();
        let m = Measure(&atlas.font);
        let mut screen = PackScreen::new(&m, 480, 320, false, Vec::new(), &[]);
        assert!(!screen.button_at(&m, 0.0, 0.0));
        assert!(!screen.button_at(
            &m,
            screen.search.x as f64 + 1.0,
            screen.search.y as f64 + 1.0
        ));
        let buttons = screen.footer();
        for (i, (x, y)) in buttons.into_iter().enumerate() {
            assert!(screen.button_at(&m, x as f64 + 1.0, y as f64 + 1.0));
            assert!(!screen.button_at(&m, (x + 150) as f64, (y + 20) as f64));
            assert_eq!(
                screen.click(&m, x as f64 + 1.0, y as f64 + 1.0),
                if i == 0 {
                    Action::OpenFolder
                } else {
                    Action::Done
                }
            );
        }
        screen.confirm = Some(Confirm {
            id: "incompatible".into(),
            title: Text::literal("Confirm"),
            message: Text::literal("Use this pack?"),
        });
        let buttons = screen
            .confirm_layout(&m, screen.confirm.as_ref().unwrap())
            .2;
        for (x, y) in buttons {
            assert!(screen.button_at(&m, x as f64 + 1.0, y as f64 + 1.0));
        }
        assert!(!screen.button_at(
            &m,
            screen.footer()[0].0 as f64 + 1.0,
            screen.footer()[0].1 as f64 + 1.0
        ));
        let (x, y) = buttons[1];
        assert_eq!(
            screen.click(&m, x as f64 + 1.0, y as f64 + 1.0),
            Action::None
        );
        assert!(!screen.confirming());
    }
}
