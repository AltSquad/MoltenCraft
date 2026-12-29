//! Books (`BookEditScreen`, `BookSignScreen`, `BookViewScreen`,
//! `LecternScreen`): writing pages of a book and quill (14 lines of 114
//! pixels, 1024 characters, 100 pages), signing it into a written book,
//! reading written books, and lecterns (placing a book, turning its pages
//! with a redstone pulse, the comparator output and taking the book).
use super::{Game, lan::LanHost};
use horizon_client::{
    containers::{BlockEntity, Lectern},
    first_person::Hand,
    hud::{HudBatch, rgba},
    item_data::{StackData, WrittenBook},
    items::ItemStack,
    menu::{Kind, Menu},
    ore_ui::{self, ButtonVariant},
    text::Text,
    ui,
};
use horizon_core::position::BlockPos;
use horizon_protocol::packets::play::{self, Clientbound as C, Serverbound as S};
use horizon_world::level::flags as level_flags;
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{KeyCode, PhysicalKey},
};

const BLACK: u32 = 0xFF00_0000;
const PARCHMENT_BG: u32 = 0xFFF5_ECCD;
const PARCHMENT_INNER: u32 = 0xFFC9_B98A;
const PAGE_CHARS: usize = 1024;
const MAX_PAGES: usize = 100;
const LINES: usize = 14;
const SWIPE_THRESHOLD: f32 = 36.0;
const SWIPE_MAX_MS: u128 = 400;

#[derive(Clone, Copy)]
struct BookSwipe {
    start_x: f32,
    start_y: f32,
    prev_cursor: usize,
    prev_highlight: usize,
    started_at: std::time::Instant,
}

struct MobileBookLayout {
    panel: [f32; 4],
    header: [f32; 4],
    close: [f32; 4],
    page: [f32; 4],
    text_x: f32,
    text_y: f32,
    text_w: f32,
    text_h: f32,
    indicator_y: f32,
    prev_btn: [f32; 4],
    next_btn: [f32; 4],
    footer_left: [f32; 4],
    footer_right: [f32; 4],
    footer_full: [f32; 4],
    visible_lines: usize,
}

impl MobileBookLayout {
    fn compute(w: f32, h: f32, gui_scale: f32, ime_focus_row: Option<usize>) -> Self {
        let insets = ore_ui::safe_insets_gui(gui_scale);
        let [cx_min, cy_min, cw, ch] = insets.content_rect(w, h);
        let panel_w = (cw - 12.0).min(264.0).max(180.0_f32.min(cw));
        let panel_x = (cx_min + (cw - panel_w) * 0.5).floor();
        let header_h = 26.0;
        let pad = 6.0;
        let footer_h = 24.0;
        let indicator_band = 15.0;
        let desired_text_h = LINES as f32 * 9.0;
        let desired_page_h = indicator_band + desired_text_h + 6.0;
        let desired_panel_h = header_h + pad + desired_page_h + pad + footer_h + pad;
        let panel_h = desired_panel_h.min(ch.max(118.0));
        let base_y = (cy_min + (ch - panel_h) * 0.5).floor();

        let page_h = (panel_h - header_h - pad - pad - footer_h - pad).max(52.0);
        let base_page_y = base_y + header_h + pad;
        let base_text_y = base_page_y + indicator_band;
        let ime_bottom_target = match ime_focus_row {
            Some(row) => (base_text_y + (row as f32 + 1.0) * 9.0 + 10.0).min(base_y + panel_h),
            None => base_y + panel_h,
        };
        let lift = ore_ui::ime_lift_y(ime_bottom_target, h, gui_scale);
        let panel_y = (base_y - lift).max(insets.top);

        let close_size = 20.0;
        let close = [
            panel_x + panel_w - close_size - 3.0,
            panel_y + ((header_h - close_size) * 0.5).floor(),
            close_size,
            close_size,
        ];

        let arrow_w = if panel_w >= 216.0 { 28.0 } else { 22.0 };
        let arrow_h = 44.0_f32.min(page_h);
        let page_y = (panel_y + header_h + pad).floor();
        let arrow_y = (page_y + (page_h - arrow_h) * 0.5).floor();
        let prev_btn = [panel_x + pad, arrow_y, arrow_w, arrow_h];
        let next_btn = [panel_x + panel_w - pad - arrow_w, arrow_y, arrow_w, arrow_h];

        let max_page_w = (panel_w - arrow_w * 2.0 - pad * 4.0).max(114.0_f32.min(panel_w - 16.0));
        let page_w = 132.0_f32.min(max_page_w);
        let page_x = (panel_x + (panel_w - page_w) * 0.5).floor();

        let text_w = 114.0_f32.min((page_w - 8.0).max(60.0));
        let text_x = (page_x + (page_w - text_w) * 0.5).floor();
        let text_y = (page_y + indicator_band).floor();
        let text_h = (page_h - indicator_band - 4.0).max(9.0);
        let visible_lines = (text_h / 9.0).floor().max(1.0).min(LINES as f32) as usize;
        let indicator_y = page_y + 4.0;

        let footer_y = (panel_y + panel_h - footer_h - pad).floor();
        let inner_w = (panel_w - pad * 2.0).max(80.0);
        let gap = 6.0;
        let half_w = ((inner_w - gap) * 0.5).floor().max(36.0);
        let footer_left = [panel_x + pad, footer_y, half_w, footer_h];
        let footer_right = [
            panel_x + pad + half_w + gap,
            footer_y,
            (inner_w - half_w - gap).max(36.0),
            footer_h,
        ];
        let footer_full = [panel_x + pad, footer_y, inner_w, footer_h];

        Self {
            panel: [panel_x, panel_y, panel_w, panel_h],
            header: [panel_x, panel_y, panel_w, header_h],
            close,
            page: [page_x, page_y, page_w, page_h],
            text_x,
            text_y,
            text_w,
            text_h,
            indicator_y,
            prev_btn,
            next_btn,
            footer_left,
            footer_right,
            footer_full,
            visible_lines,
        }
    }
}

fn book_title_box() -> ui::EditBox {
    let mut edit = ui::EditBox::new(0.0, 0.0, 114.0, 9.0);
    edit.bordered = false;
    edit.max_length = 15;
    edit.text_color = BLACK;
    edit.focused = true;
    edit
}
fn book_page_box() -> ui::EditBox {
    let mut edit = ui::EditBox::new(0.0, 0.0, 114.0, 9.0);
    edit.bordered = false;
    edit.multiline = true;
    edit.max_length = PAGE_CHARS;
    edit.text_color = BLACK;
    edit.focused = true;
    edit
}

pub(super) enum BookScreen {
    Edit {
        /// Inventory slot of the book (the selected hotbar slot).
        slot: usize,
        pages: Vec<String>,
        page: usize,
        signing: bool,
        title: String,
        /// BookSignScreen's title box (`EditBox` of 15).
        title_edit: ui::EditBox,
        /// BookEditScreen's page (`MultiLineEditBox`).
        page_edit: ui::EditBox,
        /// Pending horizontal page-flip swipe gesture on mobile.
        swipe: Option<BookSwipe>,
    },
    View {
        pages: Vec<Text>,
        page: usize,
        lectern: Option<(i32, i32, i32)>,
        /// Pending horizontal page-flip swipe gesture on mobile.
        swipe: Option<BookSwipe>,
    },
}
/// The pages a book screen reads: a written book's components (so their
/// click events stay), else a writable book's text.
fn view_pages(data: Option<&StackData>) -> Vec<Text> {
    let Some(data) = data else { return Vec::new() };
    let Some(w) = &data.written else {
        return data.writable_pages.iter().map(Text::literal).collect();
    };
    let tagged = w.page_tags.len() == w.pages.len();
    w.pages
        .iter()
        .enumerate()
        .map(|(i, page)| match tagged.then(|| &w.page_tags[i]) {
            // A component object, or a component list (`ComponentSerialization`
            // takes both; servers behind ViaVersion send the list form).
            Some(
                tag @ (horizon_world::nbt::Tag::Compound(_) | horizon_world::nbt::Tag::List(_)),
            ) => horizon_client::entity_nbt::name_text(tag),
            _ => Text::literal(page),
        })
        .collect()
}
impl Game<'_> {
    fn book_lines(&self, page: &str) -> Vec<Text> {
        self.page_lines(&Text::literal(page))
    }
    fn page_lines(&self, page: &Text) -> Vec<Text> {
        self.gui.atlas.font.split(page, 114.0)
    }
    /// `BookViewScreen.mouseClicked`: the click event of the text under the
    /// cursor on the page.
    fn book_link_at(&self, page: &Text, left: f32) -> Option<horizon_client::text::ClickEvent> {
        self.book_link_at_origin(page, left + 36.0, 32.0)
    }
    fn book_link_at_origin(
        &self,
        page: &Text,
        origin_x: f32,
        origin_y: f32,
    ) -> Option<horizon_client::text::ClickEvent> {
        let (mx, my) = self.cursor;
        let row = ((my - origin_y) / 9.0).floor();
        if row < 0.0 || row >= LINES as f32 {
            return None;
        }
        let lines = self.page_lines(page);
        let line = lines.get(row as usize)?.resolve_legacy();
        let mut x = mx - origin_x;
        if x < 0.0 {
            return None;
        }
        for (c, style) in line.chars() {
            x -= self.gui.atlas.font.advance(c, style);
            if x < 0.0 {
                return style.click.clone();
            }
        }
        None
    }
    /// `BookViewScreen.handleClickEvent`: a page link turns to its page
    /// (`forcePage`), a web link goes through the confirm-link flow.
    fn book_follow_link(
        &mut self,
        link: horizon_client::text::ClickEvent,
        count: usize,
        lectern: Option<(i32, i32, i32)>,
    ) {
        use horizon_client::text::ClickEvent;
        match link {
            ClickEvent::ChangePage(target) => {
                let target = (target - 1).clamp(0, count.saturating_sub(1) as i32);
                let Some(BookScreen::View { page, .. }) = self.book.as_mut() else {
                    return;
                };
                if let Some(key) = lectern {
                    // LecternScreen.forcePage: the menu's button 100 + page.
                    if target != *page as i32 {
                        self.lectern_button(key, 100 + target);
                    }
                } else if target != *page as i32 {
                    *page = target as usize;
                }
            }
            ClickEvent::OpenUrl(url) => self.click_url(url),
            ClickEvent::RunCommand(command) => self.click_command(&command),
            ClickEvent::SuggestCommand(command) => {
                // defaultHandleClickEvent: the chat screen takes it over.
                if self.player.is_some() {
                    self.close_book();
                    self.open_chat(&command);
                }
            }
            ClickEvent::CopyToClipboard(value) => {
                use horizon_client::clipboard::Clipboard;
                self.clipboard.set(&value);
            }
            _ => {}
        }
    }
    /// `WritableBookItem.use` / `WrittenBookItem.use` (`Player.openItemGui`).
    /// A server's player writes in its own client's editor
    /// (`LocalPlayer.openItemGui`), and reads on its own client once told to
    /// (`ServerPlayer.openItemGui`'s ClientboundOpenBookPacket).
    pub(super) fn use_book(&mut self, stack: &ItemStack) -> bool {
        let written = match &*stack.item {
            "minecraft:writable_book" => false,
            "minecraft:written_book" => true,
            _ => return false,
        };
        if self.lan_acting.is_some() {
            if written {
                let hand = i32::from(self.hand == Hand::Off);
                self.guest_packets
                    .push(C::OpenBook(play::OpenBook { hand }));
            }
        } else if let Some(screen) = self.book_screen(stack) {
            self.open_book(screen);
        }
        self.swing_arm();
        true
    }
    /// The screen a book in hand opens: `BookEditScreen` for a book and
    /// quill, `BookViewScreen` for a written book.
    fn book_screen(&self, stack: &ItemStack) -> Option<BookScreen> {
        Some(match &*stack.item {
            "minecraft:writable_book" => {
                let mut pages = stack
                    .data()
                    .map(|d| d.writable_pages.clone())
                    .unwrap_or_default();
                if pages.is_empty() {
                    pages.push(String::new());
                }
                let mut page_edit = book_page_box();
                page_edit.set_value(&pages[0]);
                BookScreen::Edit {
                    slot: self.held_slot(),
                    pages,
                    page: 0,
                    signing: false,
                    title: String::new(),
                    title_edit: book_title_box(),
                    page_edit,
                    swipe: None,
                }
            }
            "minecraft:written_book" => BookScreen::View {
                pages: view_pages(stack.data()),
                page: 0,
                lectern: None,
                swipe: None,
            },
            _ => return None,
        })
    }
    /// `MultiPlayerGameMode.useItem`'s own use of a book and quill on a
    /// server's client: its editor opens here at once.
    pub(super) fn remote_use_book(&mut self, stack: &ItemStack) -> bool {
        if &*stack.item != "minecraft:writable_book" {
            return false;
        }
        if let Some(screen) = self.book_screen(stack) {
            self.open_book(screen);
        }
        true
    }
    /// `ClientPacketListener.handleOpenBook`: the written book in that hand.
    pub(super) fn remote_open_book(&mut self, hand: i32) {
        let hand = if hand == 1 { Hand::Off } else { Hand::Main };
        let screen = self.with_hand(hand, |g| {
            let stack = g.held().filter(|s| &*s.item == "minecraft:written_book")?;
            g.book_screen(&stack.clone())
        });
        if let Some(screen) = screen {
            self.open_book(screen);
        }
    }
    fn open_book(&mut self, screen: BookScreen) {
        self.book = Some(screen);
        self.keys.clear();
        self.right = false;
        self.capture(false);
    }
    pub(super) fn close_book(&mut self) {
        // A server's lectern: LecternScreen's menu closes (closeContainer).
        if matches!(
            self.book,
            Some(BookScreen::View {
                lectern: Some(_),
                ..
            })
        ) && self.remote.is_some()
        {
            self.remote_close_container();
        }
        self.book = None;
        self.capture(true);
    }
    /// `BookEditScreen.saveChanges` and `BookSignScreen`'s Sign and Close:
    /// trailing empty pages dropped, the book in hand updated here and, on a
    /// server's client, sent (ServerboundEditBookPacket).
    fn save_book(&mut self, sign: bool) {
        let Some(BookScreen::Edit {
            slot, pages, title, ..
        }) = self.book.take()
        else {
            return;
        };
        let mut pages = pages;
        while pages.len() > 1 && pages.last().is_some_and(String::is_empty) {
            pages.pop();
        }
        let title = sign.then(|| title.trim().to_owned());
        if self.remote.is_some() {
            self.send(S::EditBook(play::EditBook {
                slot: slot as i32,
                pages: pages.clone(),
                title: title.clone(),
            }));
        }
        self.write_book(slot, pages, title);
        self.capture(true);
    }
    /// The book and quill at `slot` takes the pages, or with a title becomes
    /// the written book its writer signed.
    fn write_book(&mut self, slot: usize, pages: Vec<String>, title: Option<String>) {
        let author = self
            .lan_acting_name
            .clone()
            .unwrap_or_else(|| super::chat::PLAYER_NAME.to_owned());
        let Some(stack) = self
            .stack_in_mut(slot)
            .as_mut()
            .filter(|s| &*s.item == "minecraft:writable_book")
        else {
            return;
        };
        if let Some(title) = title {
            let mut written = ItemStack::new("minecraft:written_book", 1);
            written.data_mut().written = Some(WrittenBook {
                title,
                author,
                generation: 0,
                pages,
                page_tags: Vec::new(),
            });
            *stack = written;
        } else {
            stack.data_mut().writable_pages = if pages.iter().all(String::is_empty) {
                Vec::new()
            } else {
                pages
            };
            stack.tidy();
        }
    }
    /// `ServerGamePacketListenerImpl.handleEditBook`: a guest's book in a
    /// hotbar slot or its off hand (`updateBookContents`, `signBook`).
    pub(super) fn lan_edit_book(&mut self, host: &mut LanHost, conn: u32, p: play::EditBook) {
        if !((0..9).contains(&p.slot) || p.slot == super::shield::OFFHAND_SLOT as i32) {
            return;
        }
        self.as_guest(host, conn, |g| {
            g.write_book(p.slot as usize, p.pages, p.title)
        });
    }
    pub(super) fn book_key(&mut self, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        if let Some(shortcut) = self.edit_shortcut(event) {
            self.book_shortcut(shortcut);
            return;
        }
        let key = match event.physical_key {
            PhysicalKey::Code(k) => Some(k),
            _ => None,
        };
        self.book_input(key, event.text.as_deref());
    }
    /// A key and the text it typed in the open book (the keyboard, or a
    /// controller's on-screen keyboard).
    pub(super) fn book_input(&mut self, key: Option<KeyCode>, text: Option<&str>) {
        match self.book.as_mut() {
            Some(BookScreen::View { .. }) => match key {
                Some(KeyCode::Escape) => self.close_book(),
                Some(KeyCode::PageUp) => self.turn_page(false),
                Some(KeyCode::PageDown) => self.turn_page(true),
                _ => {}
            },
            Some(BookScreen::Edit { signing: true, .. }) => match key {
                Some(KeyCode::Escape) => {
                    if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                        *signing = false;
                    }
                }
                Some(KeyCode::Enter | KeyCode::NumpadEnter) => {
                    let blank = self.book.as_ref().is_some_and(
                        |b| matches!(b, BookScreen::Edit { title, .. } if title.trim().is_empty()),
                    );
                    if !blank {
                        self.save_book(true);
                    }
                }
                Some(key) if self.book_title_key(key) => {}
                _ => {
                    if let Some(typed) = text {
                        self.book_title_insert(typed);
                    }
                }
            },
            Some(BookScreen::Edit { .. }) => match key {
                Some(KeyCode::Escape) => self.save_book(false),
                Some(KeyCode::PageUp) => self.turn_page(false),
                Some(KeyCode::PageDown) => self.turn_page(true),
                Some(KeyCode::ArrowUp) => self.book_move_line(-1),
                Some(KeyCode::ArrowDown) => self.book_move_line(1),
                Some(KeyCode::Enter | KeyCode::NumpadEnter) => self.page_insert("\n"),
                Some(key) if self.book_page_key(key) => {}
                _ => {
                    if let Some(typed) = text {
                        self.page_insert(typed);
                    }
                }
            },
            None => {}
        }
    }
    /// Typing for `horizon-ctl type` (`\n` is a line break).
    pub(super) fn book_type(&mut self, text: &str) {
        let text = text.replace("\\n", "\n");
        match self.book.as_mut() {
            Some(BookScreen::Edit { signing: true, .. }) => self.book_title_insert(&text),
            Some(BookScreen::Edit { .. }) => self.page_insert(&text),
            _ => {}
        }
    }
    /// `BookSignScreen.keyPressed` on the title box.
    fn book_title_key(&mut self, key: KeyCode) -> bool {
        let (ctrl, shift) = (self.has_control_down(), self.has_shift_down());
        let Some(BookScreen::Edit {
            title, title_edit, ..
        }) = self.book.as_mut()
        else {
            return false;
        };
        if !title_edit.key(key, ctrl, shift) {
            return false;
        }
        title.clone_from(&title_edit.value);
        true
    }
    fn book_title_insert(&mut self, text: &str) {
        let Some(BookScreen::Edit {
            title, title_edit, ..
        }) = self.book.as_mut()
        else {
            return;
        };
        title_edit.insert_text(text);
        title.clone_from(&title_edit.value);
    }
    /// `BookEditScreen.keyPressed` on the page, apart from the line moves.
    fn book_page_key(&mut self, key: KeyCode) -> bool {
        let (ctrl, shift) = (self.has_control_down(), self.has_shift_down());
        let before = match self.book.as_ref() {
            Some(BookScreen::Edit { page_edit, .. }) => Some((
                page_edit.value.clone(),
                page_edit.cursor,
                page_edit.highlight,
            )),
            _ => return false,
        };
        let handled = if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
            page_edit.key(key, ctrl, shift)
        } else {
            false
        };
        if handled {
            self.page_keep(before);
        }
        handled
    }
    /// One character at a time, so a page stops at the last character that fits.
    fn page_insert(&mut self, text: &str) {
        for c in text.chars() {
            self.page_change(|edit| edit.insert_text(&c.to_string()));
        }
    }
    /// Ctrl+A/C/V/X: the title box while signing, else the page.
    pub(super) fn book_shortcut(&mut self, shortcut: horizon_client::clipboard::EditShortcut) {
        let signing = matches!(self.book, Some(BookScreen::Edit { signing: true, .. }));
        if signing {
            if let Some(BookScreen::Edit {
                title, title_edit, ..
            }) = self.book.as_mut()
            {
                title_edit.shortcut(shortcut, &mut self.clipboard);
                title.clone_from(&title_edit.value);
            }
            return;
        }
        let before = match self.book.as_ref() {
            Some(BookScreen::Edit { page_edit, .. }) => Some((
                page_edit.value.clone(),
                page_edit.cursor,
                page_edit.highlight,
            )),
            _ => None,
        };
        if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
            page_edit.shortcut(shortcut, &mut self.clipboard);
        }
        self.page_keep(before);
    }
    /// Edit the page box, then keep it only within 14 lines and 1024 characters.
    fn page_change(&mut self, f: impl FnOnce(&mut ui::EditBox)) -> bool {
        let before = match self.book.as_ref() {
            Some(BookScreen::Edit { page_edit, .. }) => Some((
                page_edit.value.clone(),
                page_edit.cursor,
                page_edit.highlight,
            )),
            _ => return false,
        };
        let ran = if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
            f(page_edit);
            true
        } else {
            false
        };
        ran && self.page_keep(before)
    }
    /// Write the page, or put the previous text back when it no longer fits.
    fn page_keep(&mut self, before: Option<(String, usize, usize)>) -> bool {
        let next = match self.book.as_ref() {
            Some(BookScreen::Edit { page_edit, .. }) => page_edit.value.clone(),
            _ => return false,
        };
        let ok = next.chars().count() <= PAGE_CHARS && self.book_lines(&next).len() <= LINES;
        let Some(BookScreen::Edit {
            pages,
            page,
            page_edit,
            ..
        }) = self.book.as_mut()
        else {
            return false;
        };
        if ok {
            pages[*page].clone_from(&page_edit.value);
        } else if let Some((value, cursor, highlight)) = before {
            page_edit.value = value;
            page_edit.cursor = cursor;
            page_edit.highlight = highlight;
        }
        ok
    }
    /// ArrowUp and ArrowDown move a visual line, keeping the column.
    fn book_move_line(&mut self, dir: isize) {
        let shift = self.has_shift_down();
        let (text, cursor) = match self.book.as_ref() {
            Some(BookScreen::Edit {
                pages,
                page,
                page_edit,
                ..
            }) => (pages[*page].clone(), page_edit.cursor),
            _ => return,
        };
        let rows = self.page_rows(&text);
        let (x, line) = self.caret_on(&text, &rows, cursor);
        let next = (line as isize + dir).clamp(0, rows.len() as isize - 1) as usize;
        let (start, end) = rows[next];
        let chars: Vec<char> = text.chars().collect();
        let slice: String = chars[start..end].iter().collect();
        let pos = start + self.gui.atlas.font.fit(&slice, x);
        if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
            page_edit.set_cursor(pos, shift);
        }
    }
    /// Wrapped rows of a page as character ranges, the same breaks as `font.split`.
    fn page_rows(&self, page: &str) -> Vec<(usize, usize)> {
        let font = &self.gui.atlas.font;
        let chars: Vec<char> = page.chars().collect();
        let mut rows = Vec::new();
        let mut start = 0;
        while start < chars.len() {
            let mut end = chars.len();
            let mut next = chars.len();
            let mut last_space = None;
            for i in start..chars.len() {
                if chars[i] == '\n' {
                    end = i;
                    next = i + 1;
                    break;
                }
                if chars[i] == ' ' {
                    last_space = Some(i);
                }
                let slice: String = chars[start..=i].iter().collect();
                if font.width(&slice) > 114.0 {
                    match last_space {
                        Some(s) if s > start => {
                            end = s;
                            next = s + 1;
                        }
                        _ => {
                            end = i.max(start + 1);
                            next = end;
                        }
                    }
                    break;
                }
            }
            rows.push((start, end));
            start = next;
            if start == chars.len() && chars.last() == Some(&'\n') {
                rows.push((chars.len(), chars.len()));
            }
        }
        if rows.is_empty() {
            rows.push((0, 0));
        }
        rows
    }
    /// GUI x of the caret and the row it sits on.
    fn caret_on(&self, page: &str, rows: &[(usize, usize)], cursor: usize) -> (f32, usize) {
        let chars: Vec<char> = page.chars().collect();
        for (i, &(start, end)) in rows.iter().enumerate() {
            if cursor <= end || i + 1 == rows.len() {
                let take = cursor.saturating_sub(start).min(end.saturating_sub(start));
                let prefix: String = chars.iter().skip(start).take(take).collect();
                return (self.gui.atlas.font.width(&prefix), i);
            }
        }
        (0.0, 0)
    }
    fn page_index_at(&self, page: &str, local_x: f32, local_y: f32) -> usize {
        let rows = self.page_rows(page);
        let line = (local_y / 9.0).floor().max(0.0) as usize;
        let line = line.min(rows.len().saturating_sub(1));
        let (start, end) = rows[line];
        let chars: Vec<char> = page.chars().collect();
        let slice: String = chars[start..end].iter().collect();
        start + self.gui.atlas.font.fit(&slice, local_x.max(0.0))
    }
    /// A click on the centred title (`EditBox.onClick`).
    fn book_title_click(&mut self, field_x: f32, mx: f32) {
        let shift = self.has_shift_down();
        let Some(BookScreen::Edit {
            title, title_edit, ..
        }) = self.book.as_mut()
        else {
            return;
        };
        let tx = field_x + ((114.0 - self.gui.atlas.font.width(title)) / 2.0).floor();
        let rel = (mx - tx).max(0.0);
        let pos = self.gui.atlas.font.fit(title, rel);
        title_edit.set_cursor(pos, shift);
    }
    /// A click on the open page.
    fn book_page_click(&mut self, origin_x: f32, origin_y: f32, mx: f32, my: f32) {
        let shift = self.has_shift_down();
        let text = match self.book.as_ref() {
            Some(BookScreen::Edit { pages, page, .. }) => pages[*page].clone(),
            _ => return,
        };
        let pos = self.page_index_at(&text, mx - origin_x, my - origin_y);
        if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
            page_edit.set_cursor(pos, shift);
        }
    }
    /// The page buttons (`pageForward` adds a page while editing).
    fn turn_page(&mut self, forward: bool) {
        let mut lectern_page = None;
        match self.book.as_mut() {
            Some(BookScreen::Edit {
                pages,
                page,
                page_edit,
                ..
            }) => {
                let before = *page;
                if forward {
                    if *page + 1 >= pages.len() && pages.len() < MAX_PAGES {
                        pages.push(String::new());
                    }
                    if *page + 1 < pages.len() {
                        *page += 1;
                    }
                } else if *page > 0 {
                    *page -= 1;
                }
                if *page != before {
                    let text = pages[*page].clone();
                    page_edit.set_value(&text);
                }
            }
            Some(BookScreen::View {
                lectern: Some(key), ..
            }) => lectern_page = Some(*key),
            Some(BookScreen::View { pages, page, .. }) => {
                if forward && *page + 1 < pages.len() {
                    *page += 1;
                } else if !forward && *page > 0 {
                    *page -= 1;
                }
            }
            None => return,
        }
        // LecternScreen's page buttons click the menu's (1 back, 2 forward);
        // the page turns with the server's data slot and level event 1043.
        if let Some(key) = lectern_page {
            self.lectern_button(key, if forward { 2 } else { 1 });
            return;
        }
        self.audio
            .play("minecraft:item.book.page_turn", None, 1.0, 1.0);
    }
    fn set_lectern_powered(&mut self, key: (i32, i32, i32), powered: bool) {
        self.set_lectern_property(key, "powered", powered);
        let p = BlockPos::new(key.0, key.1, key.2);
        let state = self.world.block(key.0, key.1, key.2);
        self.with_level(|b, level, ticks| {
            let block = b.block(state);
            b.update_neighbors_at(level, ticks, BlockPos::new(p.x, p.y - 1, p.z), block);
        });
    }
    fn set_lectern_property(&mut self, key: (i32, i32, i32), name: &str, value: bool) {
        let state = self.world.block(key.0, key.1, key.2);
        let registry = self.pack.assets.registry;
        let Some(mut s) = registry.state(state).cloned() else {
            return;
        };
        if !s.properties.contains_key(name) {
            return;
        }
        s.properties.insert(name.into(), value.to_string());
        if let Some(new) = registry.id(&s) {
            let p = BlockPos::new(key.0, key.1, key.2);
            self.with_level(|b, level, ticks| {
                b.set_block(level, ticks, p, new, level_flags::UPDATE_ALL)
            });
        }
    }
    /// The 2-tick pulses of turned lecterns.
    pub(super) fn tick_lecterns(&mut self) {
        self.poll_book_swipe();
        self.follow_lectern();
        let mut done = Vec::new();
        for (key, left) in &mut self.lectern_pulses {
            *left -= 1;
            if *left <= 0 {
                done.push(*key);
            }
        }
        self.lectern_pulses.retain(|(_, left)| *left > 0);
        for key in done {
            self.set_lectern_powered(key, false);
        }
    }
    /// `LecternBlock.useItemOn`: a book goes onto an empty lectern.
    pub(super) fn use_lectern(&mut self, pos: [i32; 3], held: Option<&ItemStack>) -> bool {
        let key = (pos[0], pos[1], pos[2]);
        if &*self
            .res
            .facts()
            .get(self.world.block(pos[0], pos[1], pos[2]))
            .name
            != "minecraft:lectern"
        {
            return false;
        }
        let has_book = matches!(self.world.block_entities.get(&key), Some(BlockEntity::Lectern(l)) if l.book.is_some());
        let Some(book) = held.filter(|h| {
            matches!(
                &*h.item,
                "minecraft:writable_book" | "minecraft:written_book"
            )
        }) else {
            return false;
        };
        if has_book {
            return false;
        }
        let mut one = book.clone();
        one.count = 1;
        self.world.block_entities.insert(
            key,
            BlockEntity::Lectern(Lectern {
                book: Some(one),
                page: 0,
            }),
        );
        self.set_lectern_property(key, "has_book", true);
        if !self.creative {
            self.consume_held();
        }
        let at = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.5,
            f64::from(pos[2]) + 0.5,
        ];
        self.audio
            .play("minecraft:item.book.put", Some(at), 1.0, 1.0);
        self.container_changed(key);
        true
    }
    /// `LecternBlock.openScreen`: reading the lectern's book.
    pub(super) fn open_lectern(&mut self, pos: [i32; 3]) -> bool {
        let key = (pos[0], pos[1], pos[2]);
        let Some(BlockEntity::Lectern(l)) = self.world.block_entities.get(&key) else {
            return false;
        };
        let Some(book) = &l.book else { return false };
        let pages = view_pages(book.data());
        let page = (l.page.max(0) as usize).min(pages.len().saturating_sub(1));
        self.stats.custom("interact_with_lectern", 1);
        self.open_book(BookScreen::View {
            pages,
            page,
            lectern: Some(key),
            swipe: None,
        });
        true
    }
    /// A `LecternMenu` button of the open lectern screen: on a server it is
    /// sent (`handleInventoryButtonClick`); here the lectern's menu takes it
    /// with the player's inventory, and the screen follows the block entity.
    fn lectern_button(&mut self, key: (i32, i32, i32), id: i32) {
        if self.remote.is_some() {
            if let Some((container, _)) = self.remote.as_ref().and_then(|r| r.menu.as_ref()) {
                self.send(
                    horizon_protocol::packets::play::Serverbound::ContainerButtonClick(
                        horizon_protocol::packets::play::ContainerButtonClick {
                            container: *container,
                            button: id,
                        },
                    ),
                );
            }
            return;
        }
        let Some(mut menu) = self.lectern_menu(key) else {
            return;
        };
        for i in 0..36 {
            menu.set_player_item(i, self.inventory[i].clone());
        }
        menu.set_player_item(40, self.offhand.clone());
        menu.creative = self.creative;
        menu.selected = self.selected;
        menu.may_build = self.may_build();
        if !menu.button(&self.menu_env(), id) {
            return;
        }
        for i in 0..36 {
            self.inventory[i] = menu.player_item(i).cloned();
        }
        self.offhand = menu.player_item(40).cloned();
        for stack in std::mem::take(&mut menu.dropped) {
            self.player_drop(stack);
        }
        self.lectern_menu_done(key, &menu);
        self.follow_lectern();
    }
    /// The `book` control command: a button of the open book or lectern
    /// screen (the page arrows, Take Book, Done), then its page.
    pub(super) fn book_control(
        &mut self,
        action: Option<&str>,
    ) -> horizon_client::Result<serde_json::Value> {
        let lectern = match &self.book {
            Some(BookScreen::View { lectern, .. }) => *lectern,
            Some(BookScreen::Edit { .. }) => None,
            None => return Err("no book is open".into()),
        };
        match action {
            None => {}
            Some("next") => self.turn_page(true),
            Some("back") => self.turn_page(false),
            Some("take") => match lectern {
                Some(key) => self.lectern_button(key, 3),
                None => return Err("not a lectern".into()),
            },
            // The book and quill's buttons: Sign, then Sign and Close; Done
            // (which saves), then Cancel.
            Some("sign") => match self.book.as_mut() {
                Some(BookScreen::Edit {
                    signing: true,
                    title,
                    ..
                }) if !title.trim().is_empty() => self.save_book(true),
                Some(BookScreen::Edit { signing, .. }) => *signing = true,
                _ => return Err("not a book and quill".into()),
            },
            Some("done") => match self.book.as_mut() {
                Some(BookScreen::Edit { signing: true, .. }) => {
                    if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                        *signing = false;
                    }
                }
                Some(BookScreen::Edit { .. }) => self.save_book(false),
                _ => self.close_book(),
            },
            Some(other) => return Err(format!("unknown book button {other}").into()),
        }
        Ok(match &self.book {
            Some(BookScreen::View {
                pages,
                page,
                lectern,
                ..
            }) => serde_json::json!({
                "page": page, "pages": pages.len(), "lectern": lectern.map(|k| [k.0, k.1, k.2]),
            }),
            Some(BookScreen::Edit { pages, page, .. }) => {
                serde_json::json!({ "page": page, "pages": pages.len(), "lectern": null })
            }
            None => serde_json::json!({ "closed": true }),
        })
    }
    /// A server's `minecraft:lectern` menu: LecternScreen, its book and
    /// page to come (`remote_lectern_book`, `remote_lectern_page`).
    pub(super) fn remote_open_lectern(&mut self, key: (i32, i32, i32)) {
        self.open_book(BookScreen::View {
            pages: Vec::new(),
            page: 0,
            lectern: Some(key),
            swipe: None,
        });
    }
    /// `LecternScreen.bookChanged`: the menu's book slot.
    pub(super) fn remote_lectern_book(&mut self, book: Option<ItemStack>) {
        if let Some(BookScreen::View {
            lectern: Some(_),
            pages,
            page,
            ..
        }) = self.book.as_mut()
        {
            *pages = view_pages(book.as_ref().and_then(ItemStack::data));
            *page = (*page).min(pages.len().saturating_sub(1));
        }
    }
    /// `LecternScreen.pageChanged`: the menu's page data slot.
    pub(super) fn remote_lectern_page(&mut self, value: i32) {
        if let Some(BookScreen::View {
            lectern: Some(_),
            pages,
            page,
            ..
        }) = self.book.as_mut()
        {
            *page = (value.max(0) as usize).min(pages.len().saturating_sub(1));
        }
    }
    /// The server closed its lectern menu; false when none is open.
    pub(super) fn remote_lectern_closed(&mut self) -> bool {
        if !matches!(
            self.book,
            Some(BookScreen::View {
                lectern: Some(_),
                ..
            })
        ) {
            return false;
        }
        if let Some(r) = self.remote.as_mut() {
            r.menu = None;
            r.menu_title = None;
        }
        self.book = None;
        self.capture(true);
        true
    }
    /// `LecternMenu` over the lectern at `key` (the menu engine, for the
    /// local player and LAN guests alike): its book and page.
    pub(super) fn lectern_menu(&self, key: (i32, i32, i32)) -> Option<Menu> {
        let Some(BlockEntity::Lectern(l)) = self.world.block_entities.get(&key) else {
            return None;
        };
        let mut menu = Menu::new(Kind::Lectern);
        menu.set_slot(&self.menu_env(), 0, l.book.clone());
        menu.data[0] = l.page;
        Some(menu)
    }
    /// The lectern menu's book and page back in the block entity: a new page
    /// is `LecternBlock.signalPageChange` (the 2-tick pulse, level event
    /// 1043), a book gone `onBookItemRemove` (`resetBookState`).
    pub(super) fn lectern_menu_done(&mut self, key: (i32, i32, i32), menu: &Menu) {
        let Some(BlockEntity::Lectern(l)) = self.world.block_entities.get_mut(&key) else {
            return;
        };
        let (had, before) = (l.book.is_some(), l.page);
        l.book = menu.slot(0).cloned();
        l.page = menu.data[0];
        if had && l.book.is_none() {
            self.set_lectern_powered(key, false);
            self.set_lectern_property(key, "has_book", false);
            self.container_changed(key);
        } else if menu.data[0] != before {
            self.set_lectern_powered(key, true);
            self.lectern_pulses.push((key, 2));
            self.level_event_at(1043, [key.0, key.1, key.2], 0);
            self.container_changed(key);
        }
    }
    /// The open lectern screen follows its block entity (`LecternScreen`'s
    /// menu listener): the page, and closing once the book is gone.
    pub(super) fn follow_lectern(&mut self) {
        let Some(BookScreen::View {
            lectern: Some(key),
            page,
            pages,
            ..
        }) = self.book.as_mut()
        else {
            return;
        };
        if self.remote.is_some() {
            return;
        }
        match self.world.block_entities.get(key) {
            Some(BlockEntity::Lectern(l)) if l.book.is_some() => {
                *page = (l.page.max(0) as usize).min(pages.len().saturating_sub(1));
            }
            _ => self.close_book(),
        }
    }
    fn mobile_ime_focus_row(&self) -> Option<usize> {
        match &self.book {
            Some(BookScreen::Edit { signing: true, .. }) => Some(3),
            Some(BookScreen::Edit {
                pages,
                page,
                page_edit,
                ..
            }) => {
                let text = &pages[*page];
                let rows = self.page_rows(text);
                let (_, row) = self.caret_on(text, &rows, page_edit.cursor);
                Some(row)
            }
            _ => None,
        }
    }
    fn poll_book_swipe(&mut self) {
        if !ore_ui::mobile_ui_active() {
            return;
        }
        let swipe = match &self.book {
            Some(BookScreen::Edit {
                signing: false,
                swipe: Some(sw),
                ..
            })
            | Some(BookScreen::View {
                swipe: Some(sw), ..
            }) => *sw,
            _ => return,
        };
        if swipe.started_at.elapsed().as_millis() > SWIPE_MAX_MS {
            self.clear_book_swipe();
            return;
        }
        let (mx, my) = self.cursor;
        let dx = mx - swipe.start_x;
        let dy = my - swipe.start_y;
        if dx.abs() >= SWIPE_THRESHOLD && dx.abs() > dy.abs() * 1.6 {
            self.clear_book_swipe();
            if let Some(BookScreen::Edit { page_edit, .. }) = self.book.as_mut() {
                page_edit.cursor = swipe.prev_cursor.min(ui::char_len(&page_edit.value));
                page_edit.highlight = swipe.prev_highlight.min(ui::char_len(&page_edit.value));
            }
            self.turn_page(dx < 0.0);
        }
    }
    fn clear_book_swipe(&mut self) {
        match self.book.as_mut() {
            Some(BookScreen::Edit { swipe, .. }) | Some(BookScreen::View { swipe, .. }) => {
                *swipe = None;
            }
            None => {}
        }
    }
    /// Explicit pointer drag hook for host loops that forward move events.
    #[allow(dead_code)]
    pub(super) fn book_drag(&mut self) {
        self.poll_book_swipe();
    }
    /// Explicit pointer release hook for host loops that forward release events.
    #[allow(dead_code)]
    pub(super) fn book_release(&mut self) {
        self.poll_book_swipe();
        self.clear_book_swipe();
    }
    pub(super) fn book_click(&mut self, size: [u32; 2]) {
        let b = HudBatch::new(size);
        let (w, left) = (b.width, ((b.width - 192.0) / 2.0).floor());
        let (mx, my) = self.cursor;
        let click = |game: &mut Self| {
            game.audio
                .play("minecraft:ui.button.click", None, 0.25, 1.0)
        };
        if ore_ui::mobile_ui_active() {
            let layout =
                MobileBookLayout::compute(b.width, b.height, b.scale, self.mobile_ime_focus_row());
            let hit = |r: [f32; 4]| ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], mx, my);
            match &self.book {
                Some(BookScreen::Edit {
                    signing: true,
                    title,
                    ..
                }) => {
                    let blank = title.trim().is_empty();
                    if hit(layout.close) || hit(layout.footer_left) {
                        click(self);
                        if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                            *signing = false;
                        }
                    } else if hit(layout.footer_right) && !blank {
                        click(self);
                        self.save_book(true);
                    } else if hit([
                        layout.text_x - 2.0,
                        layout.text_y + 14.0,
                        layout.text_w + 4.0,
                        15.0,
                    ]) {
                        self.book_title_click(layout.text_x, mx);
                    }
                }
                Some(BookScreen::Edit {
                    page, page_edit, ..
                }) => {
                    let page = *page;
                    let prev_cursor = page_edit.cursor;
                    let prev_highlight = page_edit.highlight;
                    if hit(layout.close) || hit(layout.footer_right) {
                        click(self);
                        self.save_book(false);
                    } else if hit(layout.footer_left) {
                        click(self);
                        if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                            *signing = true;
                        }
                    } else if hit(layout.next_btn) {
                        self.turn_page(true);
                    } else if page > 0 && hit(layout.prev_btn) {
                        self.turn_page(false);
                    } else if hit(layout.page) {
                        let text_rect = [
                            layout.text_x,
                            layout.text_y,
                            layout.text_w,
                            layout.text_h,
                        ];
                        if hit(text_rect) {
                            self.book_page_click(layout.text_x, layout.text_y, mx, my);
                        }
                        if let Some(BookScreen::Edit { swipe, .. }) = self.book.as_mut() {
                            *swipe = Some(BookSwipe {
                                start_x: mx,
                                start_y: my,
                                prev_cursor,
                                prev_highlight,
                                started_at: std::time::Instant::now(),
                            });
                        }
                    }
                }
                Some(BookScreen::View {
                    pages,
                    page,
                    lectern,
                    ..
                }) => {
                    let (page, count, lectern) = (*page, pages.len(), *lectern);
                    if hit(layout.close) {
                        click(self);
                        self.close_book();
                    } else if page + 1 < count && hit(layout.next_btn) {
                        self.turn_page(true);
                    } else if page > 0 && hit(layout.prev_btn) {
                        self.turn_page(false);
                    } else if let Some(link) = pages
                        .get(page)
                        .and_then(|t| self.book_link_at_origin(t, layout.text_x, layout.text_y))
                    {
                        self.book_follow_link(link, count, lectern);
                    } else if let Some(key) = lectern {
                        if hit(layout.footer_left) {
                            click(self);
                            self.lectern_button(key, 3);
                        } else if hit(layout.footer_right) {
                            click(self);
                            self.close_book();
                        } else if hit(layout.page) {
                            if let Some(BookScreen::View { swipe, .. }) = self.book.as_mut() {
                                *swipe = Some(BookSwipe {
                                    start_x: mx,
                                    start_y: my,
                                    prev_cursor: 0,
                                    prev_highlight: 0,
                                    started_at: std::time::Instant::now(),
                                });
                            }
                        }
                    } else if hit(layout.footer_full) {
                        click(self);
                        self.close_book();
                    } else if hit(layout.page) {
                        if let Some(BookScreen::View { swipe, .. }) = self.book.as_mut() {
                            *swipe = Some(BookSwipe {
                                start_x: mx,
                                start_y: my,
                                prev_cursor: 0,
                                prev_highlight: 0,
                                started_at: std::time::Instant::now(),
                            });
                        }
                    }
                }
                None => {}
            }
            return;
        }
        let inside =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        match &self.book {
            Some(BookScreen::Edit {
                signing: true,
                title,
                ..
            }) => {
                let blank = title.trim().is_empty();
                if inside(w / 2.0 - 100.0, 196.0, 98.0, 20.0) && !blank {
                    click(self);
                    self.save_book(true);
                } else if inside(w / 2.0 + 2.0, 196.0, 98.0, 20.0) {
                    click(self);
                    if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                        *signing = false;
                    }
                } else if inside(left + 36.0, 50.0, 114.0, 9.0) {
                    self.book_title_click(left + 36.0, mx);
                }
            }
            Some(BookScreen::Edit { page, .. }) => {
                let page = *page;
                if inside(left + 116.0, 159.0, 23.0, 13.0) {
                    self.turn_page(true);
                } else if page > 0 && inside(left + 43.0, 159.0, 23.0, 13.0) {
                    self.turn_page(false);
                } else if inside(w / 2.0 - 100.0, 196.0, 98.0, 20.0) {
                    click(self);
                    if let Some(BookScreen::Edit { signing, .. }) = self.book.as_mut() {
                        *signing = true;
                    }
                } else if inside(w / 2.0 + 2.0, 196.0, 98.0, 20.0) {
                    click(self);
                    self.save_book(false);
                } else if inside(left + 36.0, 32.0, 114.0, 14.0 * 9.0) {
                    self.book_page_click(left + 36.0, 32.0, mx, my);
                }
            }
            Some(BookScreen::View {
                pages,
                page,
                lectern,
                ..
            }) => {
                let (page, count, lectern) = (*page, pages.len(), *lectern);
                // The text's click event first, then the buttons.
                if let Some(link) = pages.get(page).and_then(|t| self.book_link_at(t, left)) {
                    self.book_follow_link(link, count, lectern);
                } else if page + 1 < count && inside(left + 116.0, 159.0, 23.0, 13.0) {
                    self.turn_page(true);
                } else if page > 0 && inside(left + 43.0, 159.0, 23.0, 13.0) {
                    self.turn_page(false);
                } else if let Some(key) = lectern {
                    if inside(w / 2.0 - 100.0, 196.0, 98.0, 20.0) {
                        click(self);
                        self.close_book();
                    } else if inside(w / 2.0 + 2.0, 196.0, 98.0, 20.0) {
                        click(self);
                        // LecternScreen's Take Book: the menu's button 3.
                        self.lectern_button(key, 3);
                    }
                } else if inside((w - 200.0) / 2.0, 196.0, 200.0, 20.0) {
                    click(self);
                    self.close_book();
                }
            }
            None => {}
        }
    }
    pub(super) fn draw_book(&self, batch: &mut HudBatch) {
        let Some(book) = &self.book else { return };
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let (mx, my) = self.cursor;
        let tr = |key: &str, fallback: &str| self.translate(key, fallback);
        if ore_ui::mobile_ui_active() {
            let layout =
                MobileBookLayout::compute(w, h, batch.scale, self.mobile_ime_focus_row());
            let hit = |r: [f32; 4]| ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], mx, my);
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
            let header_title = match book {
                BookScreen::Edit { signing: true, .. } => tr("book.signButton", "Sign Book"),
                BookScreen::Edit { .. } => "Book and Quill".to_owned(),
                BookScreen::View {
                    lectern: Some(_), ..
                } => "Lectern".to_owned(),
                BookScreen::View { .. } => "Written Book".to_owned(),
            };
            ore_ui::header_bar(
                batch,
                atlas,
                layout.header[0],
                layout.header[1],
                layout.header[2],
                layout.header[3],
                &header_title,
                true,
            );
            ore_ui::close_button(
                batch,
                atlas,
                layout.close[0],
                layout.close[1],
                layout.close[2],
                hit(layout.close),
                false,
            );

            // Crisp flat parchment page with 2px outer border.
            let [px, py, pw, ph] = layout.page;
            ore_ui::fill_argb(batch, atlas, px, py, pw, ph, PARCHMENT_BG);
            ore_ui::border_2px(batch, atlas, px, py, pw, ph, ore_ui::BORDER_OUTER);
            if pw > 6.0 && ph > 6.0 {
                ore_ui::border_1px(
                    batch,
                    atlas,
                    px + 2.0,
                    py + 2.0,
                    pw - 4.0,
                    ph - 4.0,
                    PARCHMENT_INNER,
                );
            }

            let draw_indicator = |batch: &mut HudBatch, page: usize, count: usize| {
                let text = horizon_protocol::text::format_java(
                    &tr("book.pageIndicator", "Page %1$s of %2$s"),
                    &[(page + 1).to_string(), count.max(1).to_string()],
                );
                let tw = HudBatch::text_width(atlas, &text);
                batch.text(
                    atlas,
                    &text,
                    layout.text_x + layout.text_w - tw,
                    layout.indicator_y,
                    BLACK,
                    false,
                );
            };
            let draw_arrows = |batch: &mut HudBatch, back: bool, forward: bool| {
                ore_ui::icon_button_glyph(
                    batch,
                    atlas,
                    layout.prev_btn[0],
                    layout.prev_btn[1],
                    layout.prev_btn[2],
                    layout.prev_btn[3],
                    "<",
                    "Previous Page",
                    ButtonVariant::Secondary,
                    back,
                    back && hit(layout.prev_btn),
                    false,
                );
                ore_ui::icon_button_glyph(
                    batch,
                    atlas,
                    layout.next_btn[0],
                    layout.next_btn[1],
                    layout.next_btn[2],
                    layout.next_btn[3],
                    ">",
                    "Next Page",
                    ButtonVariant::Secondary,
                    forward,
                    forward && hit(layout.next_btn),
                    false,
                );
            };

            match book {
                BookScreen::Edit {
                    signing: true,
                    title,
                    title_edit,
                    ..
                } => {
                    let edit = tr("book.editTitle", "Enter Book Title:");
                    let tw = HudBatch::text_width(atlas, &edit);
                    batch.text(
                        atlas,
                        &edit,
                        layout.text_x + ((layout.text_w - tw) * 0.5).floor(),
                        layout.text_y,
                        BLACK,
                        false,
                    );
                    let field_y = layout.text_y + 16.0;
                    ore_ui::fill_argb(
                        batch,
                        atlas,
                        layout.text_x - 2.0,
                        field_y - 2.0,
                        layout.text_w + 4.0,
                        15.0,
                        0xFFFF_FBF0,
                    );
                    ore_ui::border_2px(
                        batch,
                        atlas,
                        layout.text_x - 2.0,
                        field_y - 2.0,
                        layout.text_w + 4.0,
                        15.0,
                        ore_ui::ACCENT_GREEN_BRIGHT,
                    );
                    let value = &title_edit.value;
                    let tx =
                        layout.text_x + ((layout.text_w - HudBatch::text_width(atlas, value)) * 0.5).floor();
                    batch.text(atlas, value, tx, field_y + 2.0, BLACK, false);
                    if title_edit.cursor != title_edit.highlight {
                        let (a, b) = (
                            title_edit.cursor.min(title_edit.highlight),
                            title_edit.cursor.max(title_edit.highlight),
                        );
                        let pre: String = value.chars().take(a).collect();
                        let sel: String = value.chars().skip(a).take(b - a).collect();
                        let sx = tx + HudBatch::text_width(atlas, &pre);
                        batch.text_highlight(
                            atlas,
                            (sx, field_y + 1.0, HudBatch::text_width(atlas, &sel), 10.0),
                            true,
                        );
                    }
                    if title_edit.cursor_visible() {
                        let pre: String = value.chars().take(title_edit.cursor).collect();
                        batch.fill(
                            atlas,
                            tx + HudBatch::text_width(atlas, &pre),
                            field_y + 1.0,
                            1.0,
                            9.0,
                            BLACK,
                        );
                    }
                    let owner = self
                        .remote
                        .as_ref()
                        .map_or(super::chat::PLAYER_NAME, |r| r.profile_name.as_str());
                    let by = tr("book.byAuthor", "by %1$s").replace("%1$s", owner);
                    let tw = HudBatch::text_width(atlas, &by);
                    batch.text(
                        atlas,
                        &by,
                        layout.text_x + ((layout.text_w - tw) * 0.5).floor(),
                        field_y + 18.0,
                        rgba(64, 64, 64, 255),
                        false,
                    );
                    let warning = tr(
                        "book.finalizeWarning",
                        "Note! When you sign the book, it will no longer be editable.",
                    );
                    let warn_top = field_y + 34.0;
                    for (i, line) in atlas
                        .font
                        .split(&Text::literal(&warning), layout.text_w)
                        .iter()
                        .enumerate()
                    {
                        let ly = warn_top + i as f32 * 9.0;
                        if ly + 9.0 > layout.page[1] + layout.page[3] - 4.0 {
                            break;
                        }
                        batch.text_styled(atlas, line, layout.text_x, ly, BLACK, false);
                    }
                    ore_ui::button(
                        batch,
                        atlas,
                        layout.footer_left[0],
                        layout.footer_left[1],
                        layout.footer_left[2],
                        layout.footer_left[3],
                        &tr("gui.cancel", "Cancel"),
                        ButtonVariant::Secondary,
                        true,
                        hit(layout.footer_left),
                        false,
                    );
                    let can_sign = !title.trim().is_empty();
                    ore_ui::button(
                        batch,
                        atlas,
                        layout.footer_right[0],
                        layout.footer_right[1],
                        layout.footer_right[2],
                        layout.footer_right[3],
                        &tr("book.finalizeButton", "Sign and Close"),
                        ButtonVariant::Primary,
                        can_sign,
                        can_sign && hit(layout.footer_right),
                        false,
                    );
                }
                BookScreen::Edit {
                    pages,
                    page,
                    page_edit,
                    ..
                } => {
                    draw_indicator(batch, *page, pages.len());
                    let text = &pages[*page];
                    let lines = self.book_lines(text);
                    for (i, line) in lines.iter().take(layout.visible_lines).enumerate() {
                        batch.text_styled(
                            atlas,
                            line,
                            layout.text_x,
                            layout.text_y + i as f32 * 9.0,
                            BLACK,
                            false,
                        );
                    }
                    let rows = self.page_rows(text);
                    let (sel_a, sel_b) = (
                        page_edit.cursor.min(page_edit.highlight),
                        page_edit.cursor.max(page_edit.highlight),
                    );
                    if sel_a != sel_b {
                        let chars: Vec<char> = text.chars().collect();
                        for (i, &(start, end)) in
                            rows.iter().enumerate().take(layout.visible_lines)
                        {
                            let from = sel_a.max(start);
                            let to = sel_b.min(end);
                            if from >= to {
                                continue;
                            }
                            let pre: String = chars[start..from].iter().collect();
                            let sel: String = chars[from..to].iter().collect();
                            batch.text_highlight(
                                atlas,
                                (
                                    layout.text_x + atlas.font.width(&pre),
                                    layout.text_y - 1.0 + i as f32 * 9.0,
                                    atlas.font.width(&sel),
                                    9.0,
                                ),
                                true,
                            );
                        }
                    }
                    if page_edit.cursor_visible() {
                        let (x, row) = self.caret_on(text, &rows, page_edit.cursor);
                        if row < layout.visible_lines {
                            batch.fill(
                                atlas,
                                layout.text_x + x,
                                layout.text_y - 1.0 + row as f32 * 9.0,
                                1.0,
                                9.0,
                                BLACK,
                            );
                        }
                    }
                    draw_arrows(batch, *page > 0, true);
                    ore_ui::button(
                        batch,
                        atlas,
                        layout.footer_left[0],
                        layout.footer_left[1],
                        layout.footer_left[2],
                        layout.footer_left[3],
                        &tr("book.signButton", "Sign"),
                        ButtonVariant::Secondary,
                        true,
                        hit(layout.footer_left),
                        false,
                    );
                    ore_ui::button(
                        batch,
                        atlas,
                        layout.footer_right[0],
                        layout.footer_right[1],
                        layout.footer_right[2],
                        layout.footer_right[3],
                        &tr("gui.done", "Done"),
                        ButtonVariant::Primary,
                        true,
                        hit(layout.footer_right),
                        false,
                    );
                }
                BookScreen::View {
                    pages,
                    page,
                    lectern,
                    ..
                } => {
                    draw_indicator(batch, *page, pages.len());
                    if let Some(text) = pages.get(*page) {
                        for (i, line) in self
                            .page_lines(text)
                            .iter()
                            .take(layout.visible_lines)
                            .enumerate()
                        {
                            batch.text_styled(
                                atlas,
                                line,
                                layout.text_x,
                                layout.text_y + i as f32 * 9.0,
                                BLACK,
                                false,
                            );
                        }
                    }
                    draw_arrows(batch, *page > 0, *page + 1 < pages.len());
                    if lectern.is_some() {
                        ore_ui::button(
                            batch,
                            atlas,
                            layout.footer_left[0],
                            layout.footer_left[1],
                            layout.footer_left[2],
                            layout.footer_left[3],
                            &tr("lectern.take_book", "Take Book"),
                            ButtonVariant::Secondary,
                            true,
                            hit(layout.footer_left),
                            false,
                        );
                        ore_ui::button(
                            batch,
                            atlas,
                            layout.footer_right[0],
                            layout.footer_right[1],
                            layout.footer_right[2],
                            layout.footer_right[3],
                            &tr("gui.done", "Done"),
                            ButtonVariant::Primary,
                            true,
                            hit(layout.footer_right),
                            false,
                        );
                    } else {
                        ore_ui::button(
                            batch,
                            atlas,
                            layout.footer_full[0],
                            layout.footer_full[1],
                            layout.footer_full[2],
                            layout.footer_full[3],
                            &tr("gui.done", "Done"),
                            ButtonVariant::Primary,
                            true,
                            hit(layout.footer_full),
                            false,
                        );
                    }
                }
            }
            return;
        }
        let hover =
            |x: f32, y: f32, bw: f32, bh: f32| mx >= x && my >= y && mx < x + bw && my < y + bh;
        batch.fill(atlas, 0.0, 0.0, w, h, rgba(16, 16, 16, 160));
        let left = ((w - 192.0) / 2.0).floor();
        let top = 2.0;
        if let Some(mut r) = atlas.sprites.get("gui/book").copied() {
            let (du, dv) = ((r.u1 - r.u0) / r.w as f32, (r.v1 - r.v0) / r.h as f32);
            r.u1 = r.u0 + 192.0 * du;
            r.v1 = r.v0 + 192.0 * dv;
            batch.rect_uv(left, top, 192.0, 192.0, r, u32::MAX);
        }
        let page_buttons = |batch: &mut HudBatch, back: bool, forward: bool| {
            for (show, x, name) in [
                (forward, 116.0, "page_forward"),
                (back, 43.0, "page_backward"),
            ] {
                if show {
                    let sprite = if hover(left + x, top + 157.0, 23.0, 13.0) {
                        format!("gui/sprites/widget/{name}_highlighted")
                    } else {
                        format!("gui/sprites/widget/{name}")
                    };
                    batch.sprite(atlas, &sprite, left + x, top + 157.0);
                }
            }
        };
        let indicator = |batch: &mut HudBatch, page: usize, count: usize| {
            // BookViewScreen.getPageNumberMessage: 26.3's en_us template is
            // positional ("Page %1$s of %2$s").
            let text = horizon_protocol::text::format_java(
                &tr("book.pageIndicator", "Page %1$s of %2$s"),
                &[(page + 1).to_string(), count.max(1).to_string()],
            );
            let tw = HudBatch::text_width(atlas, &text);
            batch.text(atlas, &text, left + 148.0 - tw, top + 16.0, BLACK, false);
        };
        let button = |batch: &mut HudBatch, x: f32, bw: f32, label: &str, active: bool| {
            ui::button(
                batch,
                atlas,
                x,
                196.0,
                bw,
                20.0,
                &Text::literal(label),
                active,
                hover(x, 196.0, bw, 20.0),
            );
        };
        match book {
            BookScreen::Edit {
                signing: true,
                title,
                title_edit,
                ..
            } => {
                let edit = tr("book.editTitle", "Enter Book Title:");
                let tw = HudBatch::text_width(atlas, &edit);
                batch.text(
                    atlas,
                    &edit,
                    left + 36.0 + (114.0 - tw) / 2.0,
                    34.0,
                    BLACK,
                    false,
                );
                // The title box: an unbordered, centred EditBox of 114 with
                // black text and no shadow; the value alone is centred, the
                // cursor follows it.
                let value = &title_edit.value;
                let x = left + 36.0;
                let tx = x + ((114.0 - HudBatch::text_width(atlas, value)) / 2.0).floor();
                batch.text(atlas, value, tx, 50.0, BLACK, false);
                if title_edit.cursor != title_edit.highlight {
                    let (a, b) = (
                        title_edit.cursor.min(title_edit.highlight),
                        title_edit.cursor.max(title_edit.highlight),
                    );
                    let pre: String = value.chars().take(a).collect();
                    let sel: String = value.chars().skip(a).take(b - a).collect();
                    let sx = tx + HudBatch::text_width(atlas, &pre);
                    batch.text_highlight(
                        atlas,
                        (sx, 49.0, HudBatch::text_width(atlas, &sel), 11.0),
                        true,
                    );
                }
                if title_edit.cursor_visible() {
                    let pre: String = value.chars().take(title_edit.cursor).collect();
                    batch.fill(
                        atlas,
                        tx + HudBatch::text_width(atlas, &pre),
                        49.0,
                        1.0,
                        9.0,
                        BLACK,
                    );
                }
                // BookSignScreen: `owner.getName()`, the account's name on a server.
                let owner = self
                    .remote
                    .as_ref()
                    .map_or(super::chat::PLAYER_NAME, |r| r.profile_name.as_str());
                let by = tr("book.byAuthor", "by %1$s").replace("%1$s", owner);
                let tw = HudBatch::text_width(atlas, &by);
                batch.text(
                    atlas,
                    &by,
                    left + 36.0 + (114.0 - tw) / 2.0,
                    60.0,
                    rgba(64, 64, 64, 255),
                    false,
                );
                let warning = tr(
                    "book.finalizeWarning",
                    "Note! When you sign the book, it will no longer be editable.",
                );
                for (i, line) in atlas
                    .font
                    .split(&Text::literal(&warning), 114.0)
                    .iter()
                    .enumerate()
                {
                    batch.text_styled(
                        atlas,
                        line,
                        left + 36.0,
                        82.0 + i as f32 * 9.0,
                        BLACK,
                        false,
                    );
                }
                button(
                    batch,
                    w / 2.0 - 100.0,
                    98.0,
                    &tr("book.finalizeButton", "Sign and Close"),
                    !title.trim().is_empty(),
                );
                button(
                    batch,
                    w / 2.0 + 2.0,
                    98.0,
                    &tr("gui.cancel", "Cancel"),
                    true,
                );
            }
            BookScreen::Edit {
                pages,
                page,
                page_edit,
                ..
            } => {
                indicator(batch, *page, pages.len());
                let text = &pages[*page];
                let lines = self.book_lines(text);
                for (i, line) in lines.iter().take(LINES).enumerate() {
                    batch.text_styled(
                        atlas,
                        line,
                        left + 36.0,
                        top + 30.0 + i as f32 * 9.0,
                        BLACK,
                        false,
                    );
                }
                let rows = self.page_rows(text);
                let (sel_a, sel_b) = (
                    page_edit.cursor.min(page_edit.highlight),
                    page_edit.cursor.max(page_edit.highlight),
                );
                if sel_a != sel_b {
                    let chars: Vec<char> = text.chars().collect();
                    for (i, &(start, end)) in rows.iter().enumerate().take(LINES) {
                        let from = sel_a.max(start);
                        let to = sel_b.min(end);
                        if from >= to {
                            continue;
                        }
                        let pre: String = chars[start..from].iter().collect();
                        let sel: String = chars[from..to].iter().collect();
                        batch.text_highlight(
                            atlas,
                            (
                                left + 36.0 + atlas.font.width(&pre),
                                top + 29.0 + i as f32 * 9.0,
                                atlas.font.width(&sel),
                                9.0,
                            ),
                            true,
                        );
                    }
                }
                if page_edit.cursor_visible() {
                    let (x, row) = self.caret_on(text, &rows, page_edit.cursor);
                    batch.fill(
                        atlas,
                        left + 36.0 + x,
                        top + 29.0 + row as f32 * 9.0,
                        1.0,
                        9.0,
                        BLACK,
                    );
                }
                page_buttons(batch, *page > 0, true);
                button(
                    batch,
                    w / 2.0 - 100.0,
                    98.0,
                    &tr("book.signButton", "Sign"),
                    true,
                );
                button(batch, w / 2.0 + 2.0, 98.0, &tr("gui.done", "Done"), true);
            }
            BookScreen::View {
                pages,
                page,
                lectern,
                ..
            } => {
                indicator(batch, *page, pages.len());
                if let Some(text) = pages.get(*page) {
                    for (i, line) in self.page_lines(text).iter().take(LINES).enumerate() {
                        batch.text_styled(
                            atlas,
                            line,
                            left + 36.0,
                            top + 30.0 + i as f32 * 9.0,
                            BLACK,
                            false,
                        );
                    }
                }
                page_buttons(batch, *page > 0, *page + 1 < pages.len());
                if lectern.is_some() {
                    button(batch, w / 2.0 - 100.0, 98.0, &tr("gui.done", "Done"), true);
                    button(
                        batch,
                        w / 2.0 + 2.0,
                        98.0,
                        &tr("lectern.take_book", "Take Book"),
                        true,
                    );
                } else {
                    button(
                        batch,
                        (w - 200.0) / 2.0,
                        200.0,
                        &tr("gui.done", "Done"),
                        true,
                    );
                }
            }
        }
    }
}
/// `LecternBlockEntity.getRedstoneSignal`.
pub(super) fn lectern_signal(world: &horizon_client::world::World, pos: BlockPos) -> Option<i32> {
    match world.block_entities.get(&(pos.x, pos.y, pos.z)) {
        Some(BlockEntity::Lectern(l)) => Some(l.book.as_ref().map_or(0, |b| {
            let data = b.data();
            let count = data
                .and_then(|d| d.written.as_ref().map(|w| w.pages.len()))
                .or_else(|| data.map(|d| d.writable_pages.len()))
                .unwrap_or(0)
                .max(1);
            let f = if count > 1 {
                l.page as f32 / (count - 1) as f32
            } else {
                1.0
            };
            (f * 14.0).floor() as i32 + 1
        })),
        _ => None,
    }
}
