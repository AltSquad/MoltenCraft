//! The recipe book's drawing (`RecipeBookComponent.extractRenderState`,
//! `extractTooltip` and `GhostSlots.extractRenderState`) as the list of GUI
//! calls vanilla's widgets make: the background, the search `EditBox`, the
//! `RecipeBookTabButton`s, the craftable filter `CycleButton`, the
//! `RecipeBookPage` with its `RecipeButton`s, page number and arrows, the
//! `OverlayRecipeComponent` and the ghost slots, each with the pose it is
//! drawn under. The game paints them; the render parity harness compares them.
use crate::{
    items::ItemStack,
    recipe_book::{Book, BookType, Display, Entry},
};

/// A styled run of text: its characters, colour (`-1` for the call's own) and italics.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub color: i32,
    pub italic: bool,
}
impl Run {
    pub fn plain(text: impl Into<String>) -> Self {
        Run {
            text: text.into(),
            color: -1,
            italic: false,
        }
    }
}

/// How an item is drawn: `GuiGraphicsExtractor.item`, `fakeItem` or `itemDecorations`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemCall {
    Item,
    Fake,
    Decorations,
}

/// One GUI call.
#[derive(Clone, Debug)]
pub enum Call {
    /// `blit` of a texture region (the book's background).
    Blit {
        texture: &'static str,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        u: f32,
        v: f32,
        tw: i32,
        th: i32,
    },
    /// `blitSprite`, the id without its namespace.
    Sprite {
        id: String,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    },
    Fill {
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
        color: i32,
    },
    /// `textHighlight` (the search box's selection).
    Highlight { x0: i32, y0: i32, x1: i32, y1: i32 },
    Text {
        runs: Vec<Run>,
        x: i32,
        y: i32,
        color: i32,
        shadow: bool,
    },
    Item {
        call: ItemCall,
        stack: ItemStack,
        x: i32,
        y: i32,
    },
    /// A widget's tooltip lines.
    Tooltip(Vec<Vec<Run>>),
    /// The hovered recipe button's tooltip: its display stack's own tooltip,
    /// then "Right Click for More" when it has several recipes.
    ItemTooltip { stack: ItemStack, more: bool },
    /// `nextStratum`.
    Stratum,
}

/// A call and the pose (`Matrix3x2f` m00, m01, m10, m11, m20, m21) it is made under.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub call: Call,
    pub pose: [f32; 6],
}

pub const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// JOML `Matrix3x2f.translate`.
fn translate(m: [f32; 6], x: f32, y: f32) -> [f32; 6] {
    [
        m[0],
        m[1],
        m[2],
        m[3],
        m[0] * x + m[2] * y + m[4],
        m[1] * x + m[3] * y + m[5],
    ]
}
/// JOML `Matrix3x2f.scale`.
fn scale(m: [f32; 6], x: f32, y: f32) -> [f32; 6] {
    [m[0] * x, m[1] * x, m[2] * y, m[3] * y, m[4], m[5]]
}

/// The search box (`EditBox` fields).
#[derive(Clone, Debug, Default)]
pub struct Search {
    pub value: String,
    /// Cursor, selection end and first shown character, in characters.
    pub cursor: usize,
    pub highlight: usize,
    pub display: usize,
    pub focused: bool,
    /// Milliseconds since the box was focused (`TextCursorUtils.isCursorVisible`).
    pub blink_ms: u64,
}

/// A visible tab, in order: its icons, whether selected, its squeeze time left.
#[derive(Clone, Debug)]
pub struct TabView {
    pub icons: (String, Option<String>),
    pub selected: bool,
    pub anim: f32,
}

/// A recipe button: its collection has a craftable recipe; the display
/// stacks of each selected recipe; the squeeze time left.
#[derive(Clone, Debug)]
pub struct ButtonView {
    pub has_craftable: bool,
    pub entries: Vec<Vec<ItemStack>>,
    pub anim: f32,
}

/// A recipe of the overlay: craftable, and its ingredient cells (grid
/// x, y and the stacks the cell cycles through).
#[derive(Clone, Debug)]
pub struct OverlayRecipe {
    pub craftable: bool,
    pub cells: Vec<(i32, i32, Vec<ItemStack>)>,
}

/// The alternatives overlay of a button, at the corner [`overlay_origin`] gives.
#[derive(Clone, Debug)]
pub struct OverlayView {
    pub x: i32,
    pub y: i32,
    /// Craftable recipes first.
    pub recipes: Vec<OverlayRecipe>,
}

/// A ghost slot: its position in the menu, the stacks it cycles through,
/// and whether it is the result slot.
#[derive(Clone, Debug)]
pub struct GhostView {
    pub x: i32,
    pub y: i32,
    pub items: Vec<ItemStack>,
    pub result: bool,
}

/// What the recipe book shows.
pub struct Screen<'a> {
    pub book: BookType,
    /// GUI size and `widthTooNarrow`.
    pub width: i32,
    pub height: i32,
    pub narrow: bool,
    pub mouse: (i32, i32),
    /// `slotSelectTime.currentIndex()`.
    pub index: usize,
    pub filtering: bool,
    pub search: &'a Search,
    pub tabs: &'a [TabView],
    /// The current page's buttons.
    pub buttons: &'a [ButtonView],
    pub page: usize,
    pub pages: usize,
    pub overlay: Option<&'a OverlayView>,
    /// The container's corner, whether its result slot is big, and the ghost slots.
    pub ghost: Option<(i32, i32, bool, &'a [GhostView])>,
    /// Translations.
    pub translate: &'a dyn Fn(&str) -> String,
    /// `Font.width`.
    pub text_width: &'a dyn Fn(&str) -> i32,
}

impl Screen<'_> {
    /// `RecipeBookComponent.getXOrigin` and `getYOrigin`.
    pub fn origin(&self) -> (i32, i32) {
        let offset = if self.narrow { 0 } else { 86 };
        ((self.width - 147) / 2 - offset, (self.height - 166) / 2)
    }
    fn hovered(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let (mx, my) = self.mouse;
        mx >= x && my >= y && mx < x + w && my < y + h
    }
    /// `Font.plainSubstrByWidth`.
    fn substr_by_width<'s>(&self, s: &'s str, max: i32) -> &'s str {
        let mut end = 0;
        for (i, c) in s.char_indices() {
            if (self.text_width)(&s[..i + c.len_utf8()]) > max {
                break;
            }
            end = i + c.len_utf8();
        }
        &s[..end]
    }
}

/// The recipe book's calls, in vanilla's order.
pub fn draw(s: &Screen) -> Vec<Drawn> {
    let mut out = Vec::new();
    let mut put = |call: Call, pose: [f32; 6]| out.push(Drawn { call, pose });
    let (xo, yo) = s.origin();
    put(
        Call::Blit {
            texture: "textures/gui/recipe_book.png",
            x: xo,
            y: yo,
            w: 147,
            h: 166,
            u: 1.0,
            v: 1.0,
            tw: 256,
            th: 256,
        },
        IDENTITY,
    );
    search_box(s, xo + 25, yo + 13, &mut put);
    // updateTabs.
    let offset = if s.narrow { 0 } else { 86 };
    let tab_x = (s.width - 147) / 2 - offset - 30;
    let tab_y = (s.height - 166) / 2 + 3;
    for (n, tab) in s.tabs.iter().enumerate() {
        let (x, y) = (tab_x, tab_y + 27 * n as i32);
        let mut pose = IDENTITY;
        if tab.anim > 0.0 {
            let squeeze = squeeze(tab.anim);
            let (cx, cy) = ((x + 8) as f32, (y + 12) as f32);
            pose = translate(scale(translate(pose, cx, cy), 1.0, squeeze), -cx, -cy);
        }
        let sprite = if tab.selected {
            "recipe_book/tab_selected"
        } else {
            "recipe_book/tab"
        };
        let left = if tab.selected { -2 } else { 0 };
        put(sprite_call(sprite, x + left, y, 35, 27), pose);
        let fake = |id: &str, x: i32| Call::Item {
            call: ItemCall::Fake,
            stack: ItemStack::new(id, 1),
            x,
            y: y + 5,
        };
        match &tab.icons.1 {
            Some(second) => {
                put(fake(&tab.icons.0, x + 3 + left), pose);
                put(fake(second, x + 14 + left), pose);
            }
            None => put(fake(&tab.icons.0, x + 9 + left), pose),
        }
    }
    // The craftable filter.
    let (fx, fy) = (xo + 110, yo + 12);
    let hover = s.hovered(fx, fy, 26, 16);
    let prefix = if s.book == BookType::Crafting {
        "recipe_book/"
    } else {
        "recipe_book/furnace_"
    };
    let state = if s.filtering {
        "filter_enabled"
    } else {
        "filter_disabled"
    };
    put(
        sprite_call(
            &format!("{prefix}{state}{}", if hover { "_highlighted" } else { "" }),
            fx,
            fy,
            26,
            16,
        ),
        IDENTITY,
    );
    if hover {
        let key = if !s.filtering {
            "gui.recipebook.toggleRecipes.all"
        } else {
            match s.book {
                BookType::Crafting => "gui.recipebook.toggleRecipes.craftable",
                BookType::Furnace => "gui.recipebook.toggleRecipes.smeltable",
                BookType::BlastFurnace => "gui.recipebook.toggleRecipes.blastable",
                BookType::Smoker => "gui.recipebook.toggleRecipes.smokable",
            }
        };
        put(
            Call::Tooltip(vec![vec![Run::plain((s.translate)(key))]]),
            IDENTITY,
        );
    }
    // RecipeBookPage.extractRenderState.
    if s.pages > 1 {
        let text = (s.translate)("gui.recipebook.page")
            .replacen("%s", &(s.page + 1).to_string(), 1)
            .replacen("%s", &s.pages.to_string(), 1);
        let w = (s.text_width)(&text);
        put(
            Call::Text {
                runs: vec![Run::plain(text)],
                x: xo - w / 2 + 73,
                y: yo + 141,
                color: -1,
                shadow: true,
            },
            IDENTITY,
        );
    }
    let mut hovered = None;
    for (i, b) in s.buttons.iter().enumerate().take(20) {
        let (x, y) = (xo + 11 + 25 * (i as i32 % 5), yo + 31 + 25 * (i as i32 / 5));
        let many = b.entries.len() > 1;
        let sprite = match (b.has_craftable, many) {
            (true, true) => "recipe_book/slot_many_craftable",
            (true, false) => "recipe_book/slot_craftable",
            (false, true) => "recipe_book/slot_many_uncraftable",
            (false, false) => "recipe_book/slot_uncraftable",
        };
        let mut pose = IDENTITY;
        if b.anim > 0.0 {
            let squeeze = squeeze(b.anim);
            let (cx, cy) = ((x + 8) as f32, (y + 12) as f32);
            pose = translate(scale(translate(pose, cx, cy), squeeze, squeeze), -cx, -cy);
        }
        put(sprite_call(sprite, x, y, 25, 25), pose);
        let stack = display_stack(&b.entries, s.index);
        let mut offset = 4;
        if many && same_result_display(&b.entries) {
            put(
                Call::Item {
                    call: ItemCall::Item,
                    stack: stack.clone(),
                    x: x + offset + 1,
                    y: y + offset + 1,
                },
                pose,
            );
            offset -= 1;
        }
        put(
            Call::Item {
                call: ItemCall::Fake,
                stack: stack.clone(),
                x: x + offset,
                y: y + offset,
            },
            pose,
        );
        if s.hovered(x, y, 25, 25) {
            hovered = Some((stack, many));
        }
    }
    let arrows = [
        (
            s.pages > 1 && s.page + 1 < s.pages,
            xo + 93,
            "recipe_book/page_forward",
            "gui.recipebook.next_page",
        ),
        (
            s.pages > 1 && s.page > 0,
            xo + 38,
            "recipe_book/page_backward",
            "gui.recipebook.previous_page",
        ),
    ];
    for (visible, x, sprite, key) in arrows {
        if !visible {
            continue;
        }
        let hover = s.hovered(x, yo + 137, 12, 17);
        let id = if hover {
            format!("{sprite}_highlighted")
        } else {
            sprite.to_owned()
        };
        put(sprite_call(&id, x, yo + 137, 12, 17), IDENTITY);
        if hover {
            put(
                Call::Tooltip(vec![vec![Run::plain((s.translate)(key))]]),
                IDENTITY,
            );
        }
    }
    put(Call::Stratum, IDENTITY);
    if let Some(o) = s.overlay {
        overlay(s, o, &mut put);
    }
    // RecipeBookPage.extractTooltip.
    if let Some((stack, more)) = hovered
        && s.overlay.is_none()
    {
        put(Call::ItemTooltip { stack, more }, IDENTITY);
    }
    if let Some((left, top, big, ghosts)) = s.ghost {
        out.extend(ghost(s.index, left, top, big, ghosts));
    }
    out
}

/// `GhostSlots.extractRenderState` for a container whose corner is `(left, top)`.
pub fn ghost(index: usize, left: i32, top: i32, big: bool, ghosts: &[GhostView]) -> Vec<Drawn> {
    let mut out = Vec::new();
    let mut put = |call: Call, pose: [f32; 6]| out.push(Drawn { call, pose });
    let pose = translate(IDENTITY, left as f32, top as f32);
    for g in ghosts.iter().filter(|g| !g.items.is_empty()) {
        let (x, y) = (g.x, g.y);
        if g.result && big {
            put(fill(x - 4, y - 4, x + 20, y + 20, 822_018_048), pose);
        } else {
            put(fill(x, y, x + 16, y + 16, 822_018_048), pose);
        }
        let stack = g.items[index % g.items.len()].clone();
        put(
            Call::Item {
                call: ItemCall::Fake,
                stack: stack.clone(),
                x,
                y,
            },
            pose,
        );
        put(fill(x, y, x + 16, y + 16, 822_083_583), pose);
        if g.result {
            put(
                Call::Item {
                    call: ItemCall::Decorations,
                    stack,
                    x,
                    y,
                },
                pose,
            );
        }
    }
    out
}

/// `1 + 0.1 sin(t / 15 * PI)`, the squeeze of new recipes' buttons and tabs.
fn squeeze(time: f32) -> f32 {
    1.0 + 0.1 * f64::from(time / 15.0 * std::f32::consts::PI).sin() as f32
}

fn sprite_call(id: &str, x: i32, y: i32, w: i32, h: i32) -> Call {
    Call::Sprite {
        id: id.to_owned(),
        x,
        y,
        w,
        h,
    }
}
fn fill(x0: i32, y0: i32, x1: i32, y1: i32, color: i32) -> Call {
    Call::Fill {
        x0,
        y0,
        x1,
        y1,
        color,
    }
}

/// `RecipeButton.getDisplayStack`.
fn display_stack(entries: &[Vec<ItemStack>], index: usize) -> ItemStack {
    let n = entries.len().max(1);
    let (offset, entry) = (index / n, index % n);
    match entries.get(entry) {
        Some(items) if !items.is_empty() => items[offset % items.len()].clone(),
        _ => ItemStack::new("minecraft:air", 0),
    }
}
/// `RecipeButton.allRecipesHaveSameResultDisplay`.
fn same_result_display(entries: &[Vec<ItemStack>]) -> bool {
    let mut items = entries.iter().flatten();
    let Some(first) = items.next() else {
        return true;
    };
    items.all(|s| first.same_item_same_components(s))
}

/// `EditBox.extractWidgetRenderState` for the recipe book's search box.
fn search_box(s: &Screen, x: i32, y: i32, put: &mut impl FnMut(Call, [f32; 6])) {
    let b = s.search;
    let (w, h) = (81, 9 + 5);
    let sprite = if b.focused {
        "widget/text_field_highlighted"
    } else {
        "widget/text_field"
    };
    put(sprite_call(sprite, x, y, w, h), IDENTITY);
    let (text_x, text_y) = (x + 4, y + (h - 8) / 2);
    let color = -1;
    let chars: Vec<char> = b.value.chars().collect();
    let tail: String = chars[b.display.min(chars.len())..].iter().collect();
    let displayed = s.substr_by_width(&tail, w - 8).to_owned();
    let shown = displayed.chars().count();
    let rel_cursor = b.cursor as i64 - b.display as i64;
    let on_screen = rel_cursor >= 0 && rel_cursor <= shown as i64;
    let visible = b.focused && (b.blink_ms / 300).is_multiple_of(2) && on_screen;
    let mut draw_x = text_x;
    let rel_highlight = (b.highlight as i64 - b.display as i64).clamp(0, shown as i64) as usize;
    let prefix = |n: usize| displayed.chars().take(n).collect::<String>();
    if !displayed.is_empty() {
        let half = if on_screen {
            prefix(rel_cursor as usize)
        } else {
            displayed.clone()
        };
        let width = (s.text_width)(&half);
        put(
            Call::Text {
                runs: runs_of(half),
                x: draw_x,
                y: text_y,
                color,
                shadow: true,
            },
            IDENTITY,
        );
        draw_x += width + 1;
    }
    let insert = b.cursor < chars.len() || chars.len() >= 50;
    let mut cursor_x = draw_x;
    if !on_screen {
        cursor_x = if rel_cursor > 0 { text_x + w } else { text_x };
    } else if insert {
        cursor_x -= 1;
        draw_x -= 1;
    }
    if !displayed.is_empty() && on_screen && (rel_cursor as usize) < shown {
        let rest: String = displayed.chars().skip(rel_cursor as usize).collect();
        put(
            Call::Text {
                runs: runs_of(rest),
                x: draw_x,
                y: text_y,
                color,
                shadow: true,
            },
            IDENTITY,
        );
    }
    if displayed.is_empty() && !b.focused {
        // SEARCH_HINT: gray, italic.
        put(
            Call::Text {
                runs: vec![Run {
                    text: (s.translate)("gui.recipebook.search_hint"),
                    color: 0xAAAAAA,
                    italic: true,
                }],
                x: draw_x,
                y: text_y,
                color,
                shadow: true,
            },
            IDENTITY,
        );
    }
    if rel_highlight as i64 != rel_cursor {
        let highlight_x = text_x + (s.text_width)(&prefix(rel_highlight));
        put(
            Call::Highlight {
                x0: cursor_x.min(x + w),
                y0: text_y - 1,
                x1: (highlight_x - 1).min(x + w),
                y1: text_y + 1 + 9,
            },
            IDENTITY,
        );
    }
    if visible {
        if insert {
            put(
                fill(cursor_x, text_y - 1, cursor_x + 1, text_y + 10, color),
                IDENTITY,
            );
        } else {
            put(
                Call::Text {
                    runs: vec![Run::plain("_")],
                    x: cursor_x,
                    y: text_y,
                    color,
                    shadow: true,
                },
                IDENTITY,
            );
        }
    }
}
fn runs_of(text: String) -> Vec<Run> {
    if text.is_empty() {
        Vec::new()
    } else {
        vec![Run::plain(text)]
    }
}

/// `OverlayRecipeComponent.init`'s corner for `total` recipes opened from the
/// button at `(button_x, button_y)` of the book at `(xo, yo)`.
pub fn overlay_origin(button_x: i32, button_y: i32, total: usize, xo: i32, yo: i32) -> (i32, i32) {
    let total = total as i32;
    let max_row = if total <= 16 { 4 } else { 5 };
    let rows = (total as f32 / max_row as f32).ceil() as i32;
    let (mut x, mut y) = (button_x, button_y);
    let width = 25.0f32;
    let (center_x, center_y) = (xo + 147 / 2, yo + 13 + 166 / 2);
    let right = (x + total.min(max_row) * 25) as f32;
    let max_left = (center_x + 50) as f32;
    if right > max_left {
        x = (x as f32 - width * ((right - max_left) / width) as i32 as f32) as i32;
    }
    let bottom = (y + rows * 25) as f32;
    let max_bottom = (center_y + 50) as f32;
    if bottom > max_bottom {
        y = (y as f32 - width * ((bottom - max_bottom) / width).ceil()) as i32;
    }
    let top = y as f32;
    let max_top = (center_y - 100) as f32;
    if top < max_top {
        y = (y as f32 - width * ((top - max_top) / width).ceil()) as i32;
    }
    (x, y)
}

/// `OverlayRecipeComponent.extractRenderState`.
fn overlay(s: &Screen, o: &OverlayView, put: &mut impl FnMut(Call, [f32; 6])) {
    let total = o.recipes.len() as i32;
    let max_row = if total <= 16 { 4 } else { 5 };
    let (x, y) = (o.x, o.y);
    let columns = total.min(max_row);
    let height = (total as f32 / max_row as f32).ceil() as i32;
    put(
        sprite_call(
            "recipe_book/overlay_recipe",
            x,
            y,
            columns * 25 + 8,
            height * 25 + 8,
        ),
        IDENTITY,
    );
    let family = if s.book == BookType::Crafting {
        "crafting"
    } else {
        "furnace"
    };
    for (i, r) in o.recipes.iter().enumerate() {
        let i = i as i32;
        let (bx, by) = (x + 4 + 25 * (i % max_row), y + 5 + 25 * (i / max_row));
        let hover = s.hovered(bx, by, 24, 24);
        let id = format!(
            "recipe_book/{family}_overlay{}{}",
            if r.craftable { "" } else { "_disabled" },
            if hover { "_highlighted" } else { "" }
        );
        put(sprite_call(&id, bx, by, 24, 24), IDENTITY);
        let (gx, gy) = ((bx + 2) as f32, (by + 2) as f32);
        for (cx, cy, items) in &r.cells {
            let pose = translate(
                scale(
                    translate(IDENTITY, gx + (3 + cx * 7) as f32, gy + (3 + cy * 7) as f32),
                    0.375,
                    0.375,
                ),
                -8.0,
                -8.0,
            );
            put(
                Call::Item {
                    call: ItemCall::Item,
                    stack: items[s.index % items.len()].clone(),
                    x: 0,
                    y: 0,
                },
                pose,
            );
        }
    }
}

/// The ingredient cells a recipe shows in the overlay
/// (`OverlayCraftingRecipeButton` / `OverlaySmeltingRecipeButton.calculateIngredientsPositions`).
pub fn overlay_cells(book: &Book, entry: &Entry) -> Vec<(i32, i32, Vec<ItemStack>)> {
    let stacks = |ingredient| -> Vec<ItemStack> {
        book.items_of(ingredient)
            .iter()
            .map(|i| ItemStack::new(i, 1))
            .collect()
    };
    let mut out = Vec::new();
    match &entry.display {
        Display::Furnace(i) => out.push((1, 1, stacks(i))),
        Display::Shaped { .. } => {
            let requirements = entry.requirements();
            for (ingredient, grid) in entry.grid_cells(3, 3) {
                if let Some(i) = ingredient {
                    out.push((grid as i32 % 3, grid as i32 / 3, stacks(requirements[i])));
                }
            }
        }
        Display::Shapeless(list) => {
            for (i, ingredient) in list.iter().enumerate() {
                out.push((i as i32 % 3, i as i32 / 3, stacks(ingredient)));
            }
        }
    }
    out.retain(|c| !c.2.is_empty());
    out
}

// ---------------------------------------------------------------------------
// Mobile Bedrock Ore UI Recipe Book Layout & Hit-Testing
// ---------------------------------------------------------------------------

/// Mobile Ore UI recipe book geometry in GUI pixels (0px corners, SafeInsets &
/// IME-safe search bar, large touch controls).
#[derive(Clone, Debug)]
pub struct MobileBookLayout {
    pub panel: [f32; 4],
    pub header: [f32; 4],
    pub close: [f32; 4],
    pub tabs: Vec<[f32; 4]>,
    pub search_box: [f32; 4],
    pub filter_toggle: [f32; 4],
    pub filter_hit: [f32; 4],
    pub grid_well: [f32; 4],
    pub cells: Vec<[f32; 4]>,
    pub prev_page: [f32; 4],
    pub next_page: [f32; 4],
    pub page_label_center: (f32, f32),
    pub variants_btn: [f32; 4],
    pub preview_banner: [f32; 4],
}

/// Interactive hit targets of the mobile Ore UI recipe book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobileBookHit {
    Close,
    Tab(usize),
    Search,
    FilterToggle,
    Recipe(usize),
    PrevPage,
    NextPage,
    OpenVariants,
    InsidePanel,
}

/// Compute the mobile Ore UI recipe book geometry cleanly inside
/// `ore_ui::safe_insets_gui(scale)` and lifted above the soft keyboard via
/// `ore_ui::ime_lift_y` when `search_focused`.
pub fn mobile_layout(
    screen_w: f32,
    screen_h: f32,
    gui_scale: f32,
    tab_count: usize,
    search_focused: bool,
) -> MobileBookLayout {
    use crate::ore_ui;
    let insets = ore_ui::safe_insets_gui(gui_scale);
    let [cx, cy, cw, ch] = insets.content_rect(screen_w, screen_h);

    let panel_w = 158.0f32.min((cw - 8.0).max(120.0)).floor();
    let panel_h = 204.0f32.min((ch - 8.0).max(150.0)).floor();

    // When wide enough sit beside the container; on narrow screens center over it.
    let wide = cw >= 360.0;
    let px = if wide {
        (cx + ((cw - panel_w) * 0.5) - 96.0)
            .clamp(cx + 4.0, (cx + cw - panel_w - 4.0).max(cx + 4.0))
            .floor()
    } else {
        (cx + ((cw - panel_w) * 0.5))
            .clamp(cx + 4.0, (cx + cw - panel_w - 4.0).max(cx + 4.0))
            .floor()
    };
    let mut py = (cy + ((ch - panel_h) * 0.5))
        .clamp(cy + 4.0, (cy + ch - panel_h - 4.0).max(cy + 4.0))
        .floor();

    // Lift cleanly above the IME when typing in the recipe search box.
    if search_focused && insets.ime_bottom > 0.0 {
        let search_bottom = py + 68.0;
        let lift = ore_ui::ime_lift_y(search_bottom, screen_h, gui_scale);
        py = (py - lift).max(cy + 2.0).floor();
    }

    let header_h = 20.0;
    let header = [px + 2.0, py + 2.0, (panel_w - 4.0).max(0.0), header_h];
    let close_size = 18.0;
    let close = [
        (px + panel_w - close_size - 4.0).floor(),
        (py + 3.0).floor(),
        close_size,
        close_size,
    ];

    // Top Ore UI category tab strip with generous touch width.
    let tabs_y = py + header_h + 4.0;
    let tabs_h = 22.0;
    let tabs_w = (panel_w - 8.0).max(24.0);
    let count = tab_count.max(1);
    let tab_w = tabs_w / count as f32;
    let mut tabs = Vec::with_capacity(tab_count);
    for i in 0..tab_count {
        let tx = (px + 4.0 + i as f32 * tab_w).floor();
        let nx = if i + 1 == count {
            px + 4.0 + tabs_w
        } else {
            (px + 4.0 + (i + 1) as f32 * tab_w).floor()
        };
        tabs.push([tx, tabs_y, (nx - tx).max(16.0), tabs_h]);
    }

    // IME-safe search bar + Craftable Only Ore UI toggle row.
    let row_y = tabs_y + tabs_h + 4.0;
    let row_h = 16.0;
    let toggle_w = 28.0;
    let toggle_h = 14.0;
    let search_w = (panel_w - toggle_w - 16.0).max(52.0).floor();
    let search_box = [(px + 6.0).floor(), row_y, search_w, row_h];
    let filter_toggle = [
        (px + panel_w - toggle_w - 6.0).floor(),
        row_y + 1.0,
        toggle_w,
        toggle_h,
    ];
    let filter_hit = [
        (filter_toggle[0] - 4.0).floor(),
        row_y - 1.0,
        toggle_w + 8.0,
        row_h + 2.0,
    ];

    // Recessed grid well with 5x4 = 20 large touch recipe buttons (26x24px).
    let well_x = (px + 6.0).floor();
    let well_y = (row_y + row_h + 4.0).floor();
    let well_w = (panel_w - 12.0).max(100.0).floor();
    let well_h = (panel_h - (well_y - py) - 26.0).max(80.0).floor();
    let grid_well = [well_x, well_y, well_w, well_h];

    let cols = 5usize;
    let rows = 4usize;
    let inner_x = well_x + 4.0;
    let inner_y = well_y + 4.0;
    let cell_w = ((well_w - 8.0 - 4.0 * 2.0) / cols as f32).floor().max(20.0);
    let cell_h = ((well_h - 8.0 - 3.0 * 2.0) / rows as f32).floor().max(18.0);
    let mut cells = Vec::with_capacity(20);
    for i in 0..20 {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        cells.push([
            (inner_x + col * (cell_w + 2.0)).floor(),
            (inner_y + row * (cell_h + 2.0)).floor(),
            cell_w,
            cell_h,
        ]);
    }

    // Bottom navigation & variants bar.
    let nav_y = (well_y + well_h + 3.0).floor();
    let nav_h = 19.0;
    let prev_page = [(px + 6.0).floor(), nav_y, 24.0, nav_h];
    let next_page = [(px + 72.0).floor(), nav_y, 24.0, nav_h];
    let page_label_center = ((px + 51.0).floor(), (nav_y + 5.0).floor());
    let variants_btn = [
        (px + 100.0).floor(),
        nav_y,
        (panel_w - 106.0).max(40.0).floor(),
        nav_h,
    ];
    let preview_banner = [px, py, panel_w, panel_h];

    MobileBookLayout {
        panel: [px, py, panel_w, panel_h],
        header,
        close,
        tabs,
        search_box,
        filter_toggle,
        filter_hit,
        grid_well,
        cells,
        prev_page,
        next_page,
        page_label_center,
        variants_btn,
        preview_banner,
    }
}

/// Hit-test the mobile Ore UI recipe book layout.
pub fn mobile_hit_test(
    layout: &MobileBookLayout,
    cursor: (f32, f32),
    shown_recipes: usize,
    has_prev: bool,
    has_next: bool,
    has_variants: bool,
) -> Option<MobileBookHit> {
    use crate::ore_ui::rect_contains_touch;
    let [cx, cy, cw, ch] = layout.close;
    if rect_contains_touch(cx, cy, cw, ch, cursor.0, cursor.1) {
        return Some(MobileBookHit::Close);
    }
    for (i, &[tx, ty, tw, th]) in layout.tabs.iter().enumerate() {
        if rect_contains_touch(tx, ty, tw, th, cursor.0, cursor.1) {
            return Some(MobileBookHit::Tab(i));
        }
    }
    let [fx, fy, fw, fh] = layout.filter_hit;
    if rect_contains_touch(fx, fy, fw, fh, cursor.0, cursor.1) {
        return Some(MobileBookHit::FilterToggle);
    }
    let [sx, sy, sw, sh] = layout.search_box;
    if rect_contains_touch(sx, sy, sw, sh, cursor.0, cursor.1) {
        return Some(MobileBookHit::Search);
    }
    for (i, &[rx, ry, rw, rh]) in layout.cells.iter().take(shown_recipes).enumerate() {
        if rect_contains_touch(rx, ry, rw, rh, cursor.0, cursor.1) {
            return Some(MobileBookHit::Recipe(i));
        }
    }
    if has_prev {
        let [bx, by, bw, bh] = layout.prev_page;
        if rect_contains_touch(bx, by, bw, bh, cursor.0, cursor.1) {
            return Some(MobileBookHit::PrevPage);
        }
    }
    if has_next {
        let [bx, by, bw, bh] = layout.next_page;
        if rect_contains_touch(bx, by, bw, bh, cursor.0, cursor.1) {
            return Some(MobileBookHit::NextPage);
        }
    }
    if has_variants {
        let [vx, vy, vw, vh] = layout.variants_btn;
        if rect_contains_touch(vx, vy, vw, vh, cursor.0, cursor.1) {
            return Some(MobileBookHit::OpenVariants);
        }
    }
    let [px, py, pw, ph] = layout.panel;
    if crate::ore_ui::rect_contains(px, py, pw, ph, cursor.0, cursor.1) {
        return Some(MobileBookHit::InsidePanel);
    }
    None
}

/// Mobile Ore UI alternatives overlay geometry (centered cleanly over the book
/// panel inside `SafeInsets`).
#[derive(Clone, Debug)]
pub struct MobileOverlayLayout {
    pub panel: [f32; 4],
    pub header: [f32; 4],
    pub close: [f32; 4],
    pub well: [f32; 4],
    pub cells: Vec<[f32; 4]>,
}

/// Compute mobile Ore UI alternatives overlay rects for `count` recipe variants.
pub fn mobile_overlay_layout(
    book_panel: [f32; 4],
    screen_w: f32,
    screen_h: f32,
    gui_scale: f32,
    count: usize,
) -> MobileOverlayLayout {
    use crate::ore_ui;
    let insets = ore_ui::safe_insets_gui(gui_scale);
    let [cx, cy, cw, ch] = insets.content_rect(screen_w, screen_h);
    let total = count.max(1);
    let cols = if total <= 12 { 4 } else { 5 };
    let rows = total.div_ceil(cols);
    let cell = 28.0;
    let gap = 3.0;
    let well_w = cols as f32 * cell + (cols.saturating_sub(1)) as f32 * gap + 8.0;
    let well_h = rows as f32 * cell + (rows.saturating_sub(1)) as f32 * gap + 8.0;
    let header_h = 20.0;
    let pw = (well_w + 12.0).max(112.0).floor();
    let ph = (well_h + header_h + 14.0).floor();

    let px = (book_panel[0] + (book_panel[2] - pw) * 0.5)
        .clamp(cx + 4.0, (cx + cw - pw - 4.0).max(cx + 4.0))
        .floor();
    let py = (book_panel[1] + (book_panel[3] - ph) * 0.5)
        .clamp(cy + 4.0, (cy + ch - ph - 4.0).max(cy + 4.0))
        .floor();

    let header = [px + 2.0, py + 2.0, (pw - 4.0).max(0.0), header_h];
    let close = [(px + pw - 22.0).floor(), (py + 3.0).floor(), 18.0, 18.0];
    let well = [(px + 6.0).floor(), (py + header_h + 6.0).floor(), well_w, well_h];
    let mut cells = Vec::with_capacity(count);
    for i in 0..count {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;
        cells.push([
            (well[0] + 4.0 + col * (cell + gap)).floor(),
            (well[1] + 4.0 + row * (cell + gap)).floor(),
            cell,
            cell,
        ]);
    }
    MobileOverlayLayout {
        panel: [px, py, pw, ph],
        header,
        close,
        well,
        cells,
    }
}
