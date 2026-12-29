//! Command blocks: `CommandBlock`'s placement (`setPlacedBy`), its scheduled
//! tick (`execute`, `executeChain`), `BaseCommandBlock.performCommand`
//! through the command system with the block's output, and
//! `CommandBlockEditScreen` with what `handleSetCommandBlock` does with it.
use super::{Game, Screen, commands::execute::Source, lan::LanHost};
use horizon_client::{
    clipboard::{self, Clipboard},
    command::{Dispatcher, Suggestion},
    command_block::{self, CommandBlock, Mode},
    containers::BlockEntity,
    hud::{HudAtlas, HudBatch, rgba},
    ore_ui::{self, ButtonVariant},
    text::{self, Text},
    ui::{self, EditBox},
    world::World,
};
use horizon_core::position::BlockPos;
use horizon_protocol::packets::play::{self, Serverbound as S};
use horizon_world::{
    chunk::BlockState,
    level::flags,
    registry::{BlockRegistry, BlockStateId},
};
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{KeyCode, PhysicalKey},
};

type Pos = (i32, i32, i32);

/// The open `CommandBlockEditScreen`.
pub(super) struct CommandBlockScreen {
    pos: Pos,
    command: EditBox,
    previous: EditBox,
    track_output: bool,
    mode: Mode,
    conditional: bool,
    auto: bool,
    active_suggestion: usize,
}

struct MobileCmdLayout {
    panel: [f32; 4],
    header: [f32; 4],
    close: [f32; 4],
    cmd_label_y: f32,
    cmd_field: [f32; 4],
    paste_btn: [f32; 4],
    chips_y: f32,
    chips_h: f32,
    mode_btn: [f32; 4],
    cond_btn: [f32; 4],
    auto_btn: [f32; 4],
    out_label_y: f32,
    out_field: [f32; 4],
    out_toggle: [f32; 4],
    cancel_btn: [f32; 4],
    done_btn: [f32; 4],
}

impl MobileCmdLayout {
    fn compute(w: f32, h: f32, gui_scale: f32) -> Self {
        let insets = ore_ui::safe_insets_gui(gui_scale);
        let [cx_min, cy_min, cw, ch] = insets.content_rect(w, h);
        let panel_w = (cw - 12.0).min(380.0).max(220.0_f32.min(cw));
        let panel_x = (cx_min + (cw - panel_w) * 0.5).floor();
        let panel_h = 166.0_f32.min(ch.max(120.0));
        let base_y = if insets.ime_bottom > 0.0 {
            cy_min + 2.0
        } else {
            (cy_min + (ch - panel_h) * 0.5).floor()
        };
        // Guarantee header + command field + suggestion chips stay clear of the soft keyboard.
        let lift = ore_ui::ime_lift_y(base_y + 78.0, h, gui_scale);
        let panel_y = (base_y - lift).max(cy_min);

        let header_h = 24.0;
        let close_size = 18.0;
        let close = [
            panel_x + panel_w - close_size - 3.0,
            panel_y + ((header_h - close_size) * 0.5).floor(),
            close_size,
            close_size,
        ];

        let pad_x = 8.0;
        let inner_w = (panel_w - pad_x * 2.0).max(80.0);
        let content_x = panel_x + pad_x;

        let compact = panel_h < 158.0;
        let cmd_label_y = panel_y + header_h + if compact { 2.0 } else { 4.0 };
        let cmd_y = cmd_label_y + 9.0;
        let cmd_h = 20.0;
        let paste_w = 46.0_f32.min((inner_w * 0.25).floor()).max(36.0);
        let gap = 4.0;
        let cmd_field = [content_x, cmd_y, (inner_w - paste_w - gap).max(40.0), cmd_h];
        let paste_btn = [cmd_field[0] + cmd_field[2] + gap, cmd_y, paste_w, cmd_h];

        let chips_y = cmd_y + cmd_h + 3.0;
        let chips_h = 18.0;

        let toggle_y = chips_y + chips_h + if compact { 2.0 } else { 4.0 };
        let toggle_h = if compact { 18.0 } else { 20.0 };
        let tri_w = ((inner_w - gap * 2.0) / 3.0).floor().max(24.0);
        let mode_btn = [content_x, toggle_y, tri_w, toggle_h];
        let cond_btn = [content_x + tri_w + gap, toggle_y, tri_w, toggle_h];
        let auto_x = content_x + (tri_w + gap) * 2.0;
        let auto_btn = [
            auto_x,
            toggle_y,
            (content_x + inner_w - auto_x).max(24.0),
            toggle_h,
        ];

        let footer_h = if compact { 20.0 } else { 22.0 };
        let footer_y = (panel_y + panel_h - footer_h - if compact { 3.0 } else { 5.0 }).floor();
        let half_w = ((inner_w - 6.0) * 0.5).floor().max(40.0);
        let cancel_btn = [content_x, footer_y, half_w, footer_h];
        let done_btn = [
            content_x + half_w + 6.0,
            footer_y,
            (inner_w - half_w - 6.0).max(40.0),
            footer_h,
        ];

        let out_h = 18.0_f32.min((footer_y - (toggle_y + toggle_h) - 12.0).max(14.0));
        let out_y = (footer_y - out_h - if compact { 3.0 } else { 5.0 }).floor();
        let out_label_y = (out_y - 9.0).max(toggle_y + toggle_h + 1.0);
        let out_toggle_w = 28.0;
        let out_field = [
            content_x,
            out_y,
            (inner_w - out_toggle_w - gap).max(40.0),
            out_h,
        ];
        let out_toggle = [
            out_field[0] + out_field[2] + gap,
            out_y,
            out_toggle_w,
            out_h,
        ];

        Self {
            panel: [panel_x, panel_y, panel_w, panel_h],
            header: [panel_x, panel_y, panel_w, header_h],
            close,
            cmd_label_y,
            cmd_field,
            paste_btn,
            chips_y,
            chips_h,
            mode_btn,
            cond_btn,
            auto_btn,
            out_label_y,
            out_field,
            out_toggle,
            cancel_btn,
            done_btn,
        }
    }
}

fn mobile_chip_rects(
    atlas: &HudAtlas,
    layout: &MobileCmdLayout,
    suggestions: &[Suggestion],
    active_idx: usize,
) -> Vec<([f32; 4], usize)> {
    if suggestions.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let x_start = layout.cmd_field[0];
    let x_limit = layout.paste_btn[0] + layout.paste_btn[2];
    let max_w = (x_limit - x_start - 4.0).max(32.0);
    let mut x = x_start;
    let y = layout.chips_y + 1.0;
    let h = (layout.chips_h - 2.0).max(14.0);
    let start = active_idx
        .min(suggestions.len().saturating_sub(1))
        .saturating_sub(2);
    for (idx, s) in suggestions.iter().enumerate().skip(start) {
        let cw = (HudBatch::text_width(atlas, &s.text) + 12.0).clamp(28.0, max_w);
        if !out.is_empty() && x + cw > x_limit {
            break;
        }
        out.push(([x, y, cw, h], idx));
        x += cw + 3.0;
        if x >= x_limit {
            break;
        }
    }
    out
}

fn apply_suggestion_safe(input: &str, s: &Suggestion) -> (String, usize) {
    let start = s.range.0.min(input.len());
    let end = s.range.1.min(input.len()).max(start);
    if !input.is_char_boundary(start) || !input.is_char_boundary(end) {
        return (input.to_owned(), input.chars().count());
    }
    let next = format!("{}{}{}", &input[..start], s.text, &input[end..]);
    let cursor_chars = input[..start].chars().count() + s.text.chars().count();
    (next, cursor_chars)
}

/// What `ServerboundSetCommandBlockPacket` carries.
struct CommandBlockEdit {
    pos: Pos,
    command: String,
    track_output: bool,
    mode: Mode,
    conditional: bool,
    auto: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Output,
    Mode,
    Conditional,
    Auto,
    Done,
    Cancel,
}

/// `EditBox.textColorUneditable`.
const UNEDITABLE: u32 = 0xFF70_7070;

impl CommandBlockScreen {
    /// `AbstractCommandBlockEditScreen.init` and `CommandBlockEditScreen`'s
    /// buttons, in GUI pixels of a `w`×`h` screen.
    fn buttons(w: f32, h: f32) -> [(Button, f32, f32, f32); 6] {
        let mid = (w / 2.0).floor();
        let low = (h / 4.0).floor() + 132.0;
        [
            (Button::Output, mid + 130.0, 135.0, 20.0),
            (Button::Mode, mid - 154.0, 165.0, 100.0),
            (Button::Conditional, mid - 50.0, 165.0, 100.0),
            (Button::Auto, mid + 54.0, 165.0, 100.0),
            (Button::Done, mid - 154.0, low, 150.0),
            (Button::Cancel, mid + 4.0, low, 150.0),
        ]
    }
    fn label(&self, b: Button) -> Text {
        let tr = |key: &str| Text::translate(key, &[]);
        match b {
            Button::Output => Text::literal(if self.track_output { "O" } else { "X" }),
            Button::Mode => tr(self.mode.label()),
            Button::Conditional => tr(if self.conditional {
                "advMode.mode.conditional"
            } else {
                "advMode.mode.unconditional"
            }),
            Button::Auto => tr(if self.auto {
                "advMode.mode.autoexec.bat"
            } else {
                "advMode.mode.redstoneTriggered"
            }),
            Button::Done => tr("gui.done"),
            Button::Cancel => tr("gui.cancel"),
        }
    }
    /// `updatePreviousOutput`.
    fn show_previous(&mut self, block: &CommandBlock) {
        let shown = if self.track_output {
            block.last_output_string()
        } else {
            "-".to_owned()
        };
        self.previous.set_value(&shown);
    }
}

fn state_of(registry: &BlockRegistry, state: BlockStateId) -> Option<&BlockState> {
    registry.state(state)
}
fn facing_step(state: &BlockState) -> [i32; 3] {
    match state.properties.get("facing").map(String::as_str) {
        Some("down") => [0, -1, 0],
        Some("up") => [0, 1, 0],
        Some("south") => [0, 0, 1],
        Some("west") => [-1, 0, 0],
        Some("east") => [1, 0, 0],
        _ => [0, 0, -1],
    }
}
/// `Direction.toYRot`: south 0, west 90, north 180, east (and up/down) 270.
fn facing_yaw(state: &BlockState) -> f32 {
    match state.properties.get("facing").map(String::as_str) {
        Some("south") => 0.0,
        Some("west") => 90.0,
        Some("north") => 180.0,
        _ => 270.0,
    }
}
fn conditional(state: &BlockState) -> bool {
    state
        .properties
        .get("conditional")
        .is_some_and(|c| c == "true")
}
fn offset(pos: Pos, step: [i32; 3]) -> Pos {
    (pos.0 + step[0], pos.1 + step[1], pos.2 + step[2])
}
fn command_block_mut(world: &mut World, pos: Pos) -> Option<&mut CommandBlock> {
    match world.block_entities.get_mut(&pos)? {
        BlockEntity::CommandBlock(c) => Some(c),
        _ => None,
    }
}

/// `CommandBlockEntity.markConditionMet`: a conditional block needs the
/// command block behind it to have succeeded.
pub(super) fn mark_condition_met(world: &mut World, registry: &BlockRegistry, pos: Pos) -> bool {
    let Some(state) = state_of(registry, world.block(pos.0, pos.1, pos.2)) else {
        return false;
    };
    let mut met = true;
    if conditional(state) {
        let back = facing_step(state).map(|v| -v);
        let behind = offset(pos, back);
        let behind_block = state_of(registry, world.block(behind.0, behind.1, behind.2))
            .is_some_and(|s| Mode::of_block(&s.name).is_some());
        met = behind_block
            && matches!(world.block_entities.get(&behind),
                Some(BlockEntity::CommandBlock(c)) if c.success_count > 0);
    }
    if let Some(c) = command_block_mut(world, pos) {
        c.condition_met = met;
    }
    met
}

/// `CommandBlockEntity.setPowered` from `CommandBlock.setPoweredAndUpdate`
/// (the level's neighbour hook): the previous flag and `isAutomatic`; a
/// rising signal that will tick the block checks its condition.
pub(super) fn set_powered(
    world: &mut World,
    registry: &BlockRegistry,
    pos: Pos,
    powered: bool,
) -> Option<(bool, bool)> {
    let mode = state_of(registry, world.block(pos.0, pos.1, pos.2))
        .and_then(|s| Mode::of_block(&s.name))?;
    let c = command_block_mut(world, pos)?;
    let (was, auto) = (c.powered, c.auto);
    c.powered = powered;
    if command_block::power_schedules(mode, was, powered, auto) {
        mark_condition_met(world, registry, pos);
    }
    Some((was, auto))
}

/// `getAnalogOutputSignal`: the success count.
pub(super) fn analog_signal(world: &World, pos: Pos) -> Option<i32> {
    match world.block_entities.get(&pos)? {
        BlockEntity::CommandBlock(c) => Some(c.success_count),
        _ => None,
    }
}

impl Game<'_> {
    /// `Player.canUseGameMasterBlocks`: creative with game master commands.
    pub(super) fn can_use_game_master_blocks(&self) -> bool {
        self.creative && self.ui.registries.permission >= 2
    }
    /// `CommandBlock.useWithoutItem` on a server's client, which opens the
    /// screen itself (`Player.openCommandBlock`) while the server only
    /// answers the click: the block at `pos`, when it is a command block the
    /// player may edit.
    pub(super) fn open_command_block_if_editable(&mut self, pos: Pos) {
        let is_command_block = self
            .block_state_at(pos)
            .is_some_and(|state| Mode::of_block(&state.name).is_some());
        if is_command_block && self.can_use_game_master_blocks() {
            self.open_command_block(pos);
        }
    }
    fn command_block(&self, pos: Pos) -> Option<&CommandBlock> {
        match self.world.block_entities.get(&pos)? {
            BlockEntity::CommandBlock(c) => Some(c),
            _ => None,
        }
    }
    fn block_state_at(&self, pos: Pos) -> Option<&'static BlockState> {
        let registry = self.pack.assets.registry;
        state_of(registry, self.world.block(pos.0, pos.1, pos.2))
    }
    fn schedule_command_block(&mut self, pos: Pos) {
        let at = BlockPos::new(pos.0, pos.1, pos.2);
        self.with_level(|b, level, ticks| b.schedule_tick(level, ticks, at, 1));
    }
    /// `CommandBlockEntity.scheduleTick`.
    fn schedule_command_block_tick(&mut self, pos: Pos) {
        mark_condition_met(&mut self.world, self.pack.assets.registry, pos);
        self.schedule_command_block(pos);
    }
    fn update_output_signal(&mut self, pos: Pos) {
        let at = BlockPos::new(pos.0, pos.1, pos.2);
        self.with_level(|b, level, ticks| b.update_neighbour_for_output_signal(level, ticks, at));
    }

    /// `CommandBlock.setPlacedBy`: unless the item carried block entity data
    /// (`defaults` false), output tracking follows `send_command_feedback` and
    /// the block's own automatic flag; then the block takes the signal around it.
    pub(super) fn command_block_placed(&mut self, pos: Pos, defaults: bool) {
        let feedback = self.ui.rules.bool("send_command_feedback");
        let Some(name) = self.block_state_at(pos).map(|s| s.name.as_str()) else {
            return;
        };
        let auto = command_block::automatic_block(name);
        if defaults && let Some(c) = command_block_mut(&mut self.world, pos) {
            c.track_output = feedback;
            c.auto = auto;
        }
        let at = BlockPos::new(pos.0, pos.1, pos.2);
        let signal = self.with_level(|b, level, ticks| b.has_neighbor_signal(level, ticks, at));
        let registry = self.pack.assets.registry;
        if let Some((was, auto)) = set_powered(&mut self.world, registry, pos, signal)
            && signal
            && !was
            && !auto
            && !command_block::automatic_block(name)
        {
            self.schedule_command_block(pos);
        }
    }

    /// `CommandBlock.tick`.
    pub(super) fn command_block_tick(&mut self, pos: BlockPos) {
        let key = (pos.x, pos.y, pos.z);
        let Some(state) = self.block_state_at(key) else {
            return;
        };
        let Some(mode) = Mode::of_block(&state.name) else {
            return;
        };
        let Some(was_met) = self.command_block(key).map(|c| c.condition_met) else {
            return;
        };
        if mode == Mode::Auto {
            mark_condition_met(&mut self.world, self.pack.assets.registry, key);
        }
        match command_block::tick_action(mode, was_met, conditional(state)) {
            Some(true) => self.command_block_execute(key, state),
            Some(false) => {
                if let Some(c) = command_block_mut(&mut self.world, key) {
                    c.success_count = 0;
                }
            }
            None => {}
        }
        if let Some(c) = self.command_block(key)
            && command_block::repeats(mode, c.powered, c.auto)
        {
            self.schedule_command_block(key);
        }
        self.update_output_signal(key);
    }
    /// `CommandBlock.execute`: the command (or no successes without one),
    /// then the chain in front.
    fn command_block_execute(&mut self, pos: Pos, state: &BlockState) {
        let has_command = self
            .command_block(pos)
            .is_some_and(|c| !c.command.is_empty());
        if has_command {
            self.perform_command_block(pos);
        } else if let Some(c) = command_block_mut(&mut self.world, pos) {
            c.success_count = 0;
        }
        self.execute_chain(pos, facing_step(state));
    }
    /// `CommandBlock.executeChain`: the chain command blocks in front, each
    /// facing on to the next, up to `max_command_sequence_length`.
    fn execute_chain(&mut self, start: Pos, mut step: [i32; 3]) {
        let registry = self.pack.assets.registry;
        let limit = self.ui.rules.int("max_command_sequence_length");
        let mut remaining = limit;
        let mut pos = start;
        while remaining > 0 {
            remaining -= 1;
            pos = offset(pos, step);
            let Some(state) = self.block_state_at(pos) else {
                break;
            };
            if Mode::of_block(&state.name) != Some(Mode::Sequence) {
                break;
            }
            let Some(c) = self.command_block(pos) else {
                break;
            };
            if c.powered || c.auto {
                if mark_condition_met(&mut self.world, registry, pos) {
                    if !self.perform_command_block(pos) {
                        break;
                    }
                    self.update_output_signal(pos);
                } else if conditional(state)
                    && let Some(c) = command_block_mut(&mut self.world, pos)
                {
                    c.success_count = 0;
                }
            }
            step = facing_step(state);
        }
        if remaining <= 0 {
            log::warn!(
                "Command Block chain tried to execute more than {} steps!",
                limit.max(0)
            );
        }
    }
    /// `BaseCommandBlock.performCommand`: runs the command as the block, at
    /// game master level, counting the successful results. False when it
    /// already ran this game tick.
    fn perform_command_block(&mut self, pos: Pos) -> bool {
        let game_time = self.world.game_time;
        let Some(c) = command_block_mut(&mut self.world, pos) else {
            return false;
        };
        if c.last_execution == game_time {
            return false;
        }
        if c.command.eq_ignore_ascii_case("Searge") {
            c.last_output = Some(Text::literal("#itzlipofutzli"));
            c.success_count = 1;
            return true;
        }
        c.success_count = 0;
        let command = c.command.clone();
        if self.ui.rules.bool("command_blocks_work") && !command.is_empty() {
            if let Some(c) = command_block_mut(&mut self.world, pos) {
                c.last_output = None;
            }
            let Some(state) = self.block_state_at(pos) else {
                return false;
            };
            let source = Source {
                entity: None,
                pos: [
                    f64::from(pos.0) + 0.5,
                    f64::from(pos.1) + 0.5,
                    f64::from(pos.2) + 0.5,
                ],
                rot: [facing_yaw(state), 0.0],
                eyes: false,
                silent: false,
                store: None,
                dimension: self.dim,
                level: None,
                block: Some(pos),
            };
            // performPrefixedCommand: a leading slash is allowed.
            let line = command.strip_prefix('/').unwrap_or(&command).to_owned();
            let outer = self.cmds.results.replace(Vec::new());
            let level = std::mem::replace(&mut self.ui.registries.permission, 2);
            self.with_source(source, |g| g.run_command(&line));
            self.ui.registries.permission = level;
            let results = std::mem::replace(&mut self.cmds.results, outer).unwrap_or_default();
            let successes = results.iter().filter(|(success, _)| *success).count();
            if let Some(c) = command_block_mut(&mut self.world, pos) {
                c.success_count = successes as i32;
            }
        }
        if let Some(c) = command_block_mut(&mut self.world, pos) {
            c.last_execution = if c.update_last_execution {
                game_time
            } else {
                -1
            };
        }
        true
    }
    /// `CloseableCommandBlockSource.sendSystemMessage`: the block's last
    /// output, stamped with the time. Nothing when it doesn't track output
    /// (`CommandSource.NULL`).
    pub(super) fn command_block_output(&mut self, pos: Pos, message: Text) {
        if let Some(c) = command_block_mut(&mut self.world, pos)
            && c.track_output
        {
            let time = chrono::Local::now().format("[%H:%M:%S] ").to_string();
            c.last_output = Some(Text::literal(time).append(message));
        }
    }
    /// `CommandSourceStack.sendSuccess` from a command block: its output when
    /// `send_command_feedback`, and `broadcastToAdmins` when
    /// `command_block_output`.
    pub(super) fn command_block_success(&mut self, pos: Pos, message: Text) {
        let Some(name) = self
            .command_block(pos)
            .filter(|c| c.track_output)
            .map(CommandBlock::name)
        else {
            return;
        };
        let feedback = self.ui.rules.bool("send_command_feedback");
        if feedback {
            self.command_block_output(pos, message.clone());
        }
        if feedback && self.ui.rules.bool("command_block_output") {
            let broadcast = Text::translate("chat.type.admin", &[name, message])
                .with_color(text::GRAY)
                .italic();
            self.system_message(broadcast);
        }
    }

    /// `LocalPlayer.openCommandBlock`.
    pub(super) fn open_command_block(&mut self, pos: Pos) {
        let Some(block) = self.command_block(pos).cloned() else {
            return;
        };
        let Some(state) = self.block_state_at(pos) else {
            return;
        };
        let mut command = EditBox::new(0.0, 50.0, 300.0, 20.0);
        command.max_length = 32500;
        command.set_value(&block.command);
        command.focused = true;
        let mut previous = EditBox::new(0.0, 135.0, 276.0, 20.0);
        previous.max_length = 32500;
        previous.text_color = UNEDITABLE;
        previous.focused = false;
        let mut screen = CommandBlockScreen {
            pos,
            command,
            previous,
            track_output: block.track_output,
            mode: Mode::of_block(&state.name).unwrap_or(Mode::Redstone),
            conditional: conditional(state),
            auto: block.auto,
            active_suggestion: 0,
        };
        screen.show_previous(&block);
        self.command_block_screen = Some(screen);
        self.screen = Screen::CommandBlock;
        self.capture(false);
    }
    pub(super) fn close_command_block(&mut self) {
        self.command_block_screen = None;
        self.screen = Screen::Playing;
        self.capture(true);
    }
    fn command_dispatcher(&self) -> &Dispatcher {
        match self.remote.as_ref().and_then(|r| r.commands.as_ref()) {
            Some(tree) => self.mods.remote_dispatcher().unwrap_or(tree),
            None => self.mods.dispatcher(),
        }
    }
    fn command_suggestions(&self, input: &str, cursor_chars: usize) -> Vec<Suggestion> {
        let start = usize::from(input.starts_with('/'));
        let cursor_b = input
            .char_indices()
            .nth(cursor_chars)
            .map_or(input.len(), |(i, _)| i);
        let dispatcher = self.command_dispatcher();
        let parse = dispatcher.parse_at(input, start, &self.ui.registries);
        let (_, mut list) = dispatcher.suggestions(&parse, cursor_b.max(start), &self.ui.registries);
        list.truncate(24);
        list
    }
    pub(super) fn draw_command_block(&mut self, batch: &mut HudBatch) {
        let Some(mut s) = self.command_block_screen.take() else {
            return;
        };
        // AbstractCommandBlockEditScreen.tick: the block is gone.
        if self.command_block(s.pos).is_none() {
            self.close_command_block();
            return;
        }
        let atlas = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        if ore_ui::mobile_ui_active() {
            let layout = MobileCmdLayout::compute(w, h, batch.scale);
            let (mx, my) = self.cursor;
            let hit = |r: [f32; 4]| ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], mx, my);
            let suggestions = self.command_suggestions(&s.command.value, s.command.cursor);
            if s.active_suggestion >= suggestions.len() {
                s.active_suggestion = 0;
            }
            let chips = mobile_chip_rects(atlas, &layout, &suggestions, s.active_suggestion);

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
            let title = Text::translate("advMode.setCommand", &[]);
            ore_ui::header_bar_text(
                batch,
                atlas,
                layout.header[0],
                layout.header[1],
                layout.header[2],
                layout.header[3],
                &title,
                false,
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

            let label_col = ore_ui::argb_to_abgr(ore_ui::TEXT_SECONDARY);
            let cmd_label = Text::translate("advMode.command", &[]);
            batch.text_styled(
                atlas,
                &cmd_label,
                layout.cmd_field[0],
                layout.cmd_label_y,
                label_col,
                true,
            );

            s.command.x = layout.cmd_field[0];
            s.command.y = layout.cmd_field[1];
            s.command.width = layout.cmd_field[2];
            s.command.height = layout.cmd_field[3];
            s.command.focused = true;
            s.command.draw(batch, atlas, None);

            ore_ui::button(
                batch,
                atlas,
                layout.paste_btn[0],
                layout.paste_btn[1],
                layout.paste_btn[2],
                layout.paste_btn[3],
                "Paste",
                ButtonVariant::Secondary,
                true,
                hit(layout.paste_btn),
                false,
            );

            // Autocomplete chip strip directly below the command input.
            let strip_w = layout.paste_btn[0] + layout.paste_btn[2] - layout.cmd_field[0];
            ore_ui::fill_argb(
                batch,
                atlas,
                layout.cmd_field[0],
                layout.chips_y,
                strip_w,
                layout.chips_h,
                ore_ui::BG_PANEL_DARK,
            );
            ore_ui::border_2px(
                batch,
                atlas,
                layout.cmd_field[0],
                layout.chips_y,
                strip_w,
                layout.chips_h,
                ore_ui::BORDER_OUTER,
            );
            if chips.is_empty() {
                batch.text(
                    atlas,
                    "Type a command for suggestions",
                    layout.cmd_field[0] + 5.0,
                    layout.chips_y + ((layout.chips_h - 8.0) * 0.5).floor(),
                    ore_ui::argb_to_abgr(ore_ui::TEXT_MUTED),
                    false,
                );
            } else {
                for ([cx, cy, cw, ch], idx) in chips {
                    let Some(sug) = suggestions.get(idx) else {
                        continue;
                    };
                    let active = idx == s.active_suggestion;
                    let hovered = hit([cx, cy, cw, ch]);
                    ore_ui::card(batch, atlas, cx, cy, cw, ch, active, hovered);
                    let tw = HudBatch::text_width(atlas, &sug.text);
                    let tx = cx + ((cw - tw) * 0.5).floor();
                    let ty = cy + ((ch - 8.0) * 0.5).floor();
                    let fg = if active {
                        ore_ui::TEXT_PRIMARY
                    } else {
                        ore_ui::TEXT_SECONDARY
                    };
                    batch.text(atlas, &sug.text, tx, ty, ore_ui::argb_to_abgr(fg), true);
                }
            }

            // Mode / Conditional / Auto cycle buttons.
            for (btn, rect) in [
                (Button::Mode, layout.mode_btn),
                (Button::Conditional, layout.cond_btn),
                (Button::Auto, layout.auto_btn),
            ] {
                ore_ui::button_text(
                    batch,
                    atlas,
                    rect[0],
                    rect[1],
                    rect[2],
                    rect[3],
                    &s.label(btn),
                    ButtonVariant::Secondary,
                    true,
                    hit(rect),
                    false,
                );
            }

            // Previous output & Track Output toggle.
            let out_label = Text::translate("advMode.previousOutput", &[]);
            batch.text_styled(
                atlas,
                &out_label,
                layout.out_field[0],
                layout.out_label_y,
                label_col,
                true,
            );
            s.previous.x = layout.out_field[0];
            s.previous.y = layout.out_field[1];
            s.previous.width = layout.out_field[2];
            s.previous.height = layout.out_field[3];
            s.previous.focused = false;
            s.previous.draw(batch, atlas, None);

            ore_ui::button_text(
                batch,
                atlas,
                layout.out_toggle[0],
                layout.out_toggle[1],
                layout.out_toggle[2],
                layout.out_toggle[3],
                &s.label(Button::Output),
                if s.track_output {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                true,
                hit(layout.out_toggle),
                false,
            );

            // Cancel / Done footer buttons.
            ore_ui::button_text(
                batch,
                atlas,
                layout.cancel_btn[0],
                layout.cancel_btn[1],
                layout.cancel_btn[2],
                layout.cancel_btn[3],
                &s.label(Button::Cancel),
                ButtonVariant::Secondary,
                true,
                hit(layout.cancel_btn),
                false,
            );
            ore_ui::button_text(
                batch,
                atlas,
                layout.done_btn[0],
                layout.done_btn[1],
                layout.done_btn[2],
                layout.done_btn[3],
                &s.label(Button::Done),
                ButtonVariant::Primary,
                true,
                hit(layout.done_btn),
                false,
            );
            self.command_block_screen = Some(s);
            return;
        }
        let mid = (w / 2.0).floor();
        ui::menu_background(batch, atlas, 0.0, 0.0, w, h, true);
        let title = Text::translate("advMode.setCommand", &[]);
        let tw = atlas.font.width_text(&title);
        batch.text_styled(
            atlas,
            &title,
            (mid - tw / 2.0).floor(),
            20.0,
            u32::MAX,
            true,
        );
        let grey = rgba(160, 160, 160, 255);
        let label = Text::translate("advMode.command", &[]);
        batch.text_styled(atlas, &label, mid - 149.0, 40.0, grey, true);
        s.command.x = mid - 150.0;
        s.command.y = 50.0;
        s.command.width = 300.0;
        s.command.height = 20.0;
        s.command.draw(batch, atlas, None);
        if !s.previous.value.is_empty() {
            let label = Text::translate("advMode.previousOutput", &[]);
            batch.text_styled(atlas, &label, mid - 149.0, 125.0, grey, true);
            s.previous.x = mid - 150.0;
            s.previous.y = 135.0;
            s.previous.width = 276.0;
            s.previous.height = 20.0;
            s.previous.draw(batch, atlas, None);
        }
        for (b, x, y, bw) in CommandBlockScreen::buttons(w, h) {
            let hover = ui::hovered(self.cursor, x, y, bw, 20.0);
            ui::button(batch, atlas, x, y, bw, 20.0, &s.label(b), true, hover);
        }
        self.command_block_screen = Some(s);
    }
    pub(super) fn command_block_click(&mut self) {
        let Some(mut s) = self.command_block_screen.take() else {
            return;
        };
        let size = self
            .renderer
            .as_ref()
            .map_or([1, 1], |r| [r.config.width, r.config.height]);
        let b = HudBatch::new(size);
        if ore_ui::mobile_ui_active() {
            let layout = MobileCmdLayout::compute(b.width, b.height, b.scale);
            let (mx, my) = self.cursor;
            let hit = |r: [f32; 4]| ore_ui::rect_contains_touch(r[0], r[1], r[2], r[3], mx, my);
            if hit(layout.close) || hit(layout.cancel_btn) {
                self.audio.play_button_click();
                self.close_command_block();
                return;
            }
            if hit(layout.done_btn) {
                self.audio.play_button_click();
                self.set_command_block(&s);
                self.close_command_block();
                return;
            }
            if hit(layout.paste_btn) {
                self.audio.play_button_click();
                let raw = Clipboard::get(&mut self.clipboard);
                let filtered = clipboard::filter_text(&raw, false);
                if !filtered.is_empty() {
                    s.command.insert_text(&filtered);
                    s.active_suggestion = 0;
                }
                self.command_block_screen = Some(s);
                return;
            }
            let suggestions = self.command_suggestions(&s.command.value, s.command.cursor);
            let chips = mobile_chip_rects(&self.gui.atlas, &layout, &suggestions, s.active_suggestion);
            for ([cx, cy, cw, ch], idx) in chips {
                if ore_ui::rect_contains_touch(cx, cy, cw, ch, mx, my)
                    && let Some(sug) = suggestions.get(idx)
                {
                    self.audio.play_button_click();
                    let (next, cursor_chars) = apply_suggestion_safe(&s.command.value, sug);
                    s.command.set_value(&next);
                    s.command.set_cursor(cursor_chars, false);
                    s.active_suggestion = idx;
                    self.command_block_screen = Some(s);
                    return;
                }
            }
            if hit(layout.cmd_field) {
                s.command.x = layout.cmd_field[0];
                s.command.y = layout.cmd_field[1];
                s.command.width = layout.cmd_field[2];
                s.command.height = layout.cmd_field[3];
                s.command.focused = true;
                s.command
                    .click(&self.gui.atlas, mx, self.has_shift_down(), false);
                self.command_block_screen = Some(s);
                return;
            }
            if hit(layout.mode_btn) {
                self.audio.play_button_click();
                s.mode = s.mode.next();
            } else if hit(layout.cond_btn) {
                self.audio.play_button_click();
                s.conditional = !s.conditional;
            } else if hit(layout.auto_btn) {
                self.audio.play_button_click();
                s.auto = !s.auto;
            } else if hit(layout.out_toggle) {
                self.audio.play_button_click();
                s.track_output = !s.track_output;
                if let Some(block) = self.command_block(s.pos) {
                    s.show_previous(block);
                }
            }
            self.command_block_screen = Some(s);
            return;
        }
        let hit = CommandBlockScreen::buttons(b.width, b.height)
            .into_iter()
            .find(|(_, x, y, bw)| ui::hovered(self.cursor, *x, *y, *bw, 20.0))
            .map(|b| b.0);
        if hit.is_some() {
            self.audio.play_button_click();
        }
        match hit {
            Some(Button::Output) => {
                s.track_output = !s.track_output;
                if let Some(block) = self.command_block(s.pos) {
                    s.show_previous(block);
                }
            }
            Some(Button::Mode) => s.mode = s.mode.next(),
            Some(Button::Conditional) => s.conditional = !s.conditional,
            Some(Button::Auto) => s.auto = !s.auto,
            Some(Button::Done) => {
                self.set_command_block(&s);
                self.close_command_block();
                return;
            }
            Some(Button::Cancel) => {
                self.close_command_block();
                return;
            }
            None => {}
        }
        self.command_block_screen = Some(s);
    }
    /// `AbstractCommandBlockEditScreen.keyPressed`: Enter is Done, Escape
    /// cancels, the rest edits the command.
    pub(super) fn command_block_key(&mut self, event: &KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        let PhysicalKey::Code(key) = event.physical_key else {
            return;
        };
        match key {
            KeyCode::Escape => return self.close_command_block(),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if let Some(s) = self.command_block_screen.take() {
                    self.set_command_block(&s);
                }
                return self.close_command_block();
            }
            _ => {}
        }
        let ctrl = self.keys.contains(&KeyCode::ControlLeft);
        let shift = self.keys.contains(&KeyCode::ShiftLeft);
        let shortcut = self.edit_shortcut(event);
        let Some(s) = self.command_block_screen.as_mut() else {
            return;
        };
        if let Some(shortcut) = shortcut {
            s.command.shortcut(shortcut, &mut self.clipboard);
            s.active_suggestion = 0;
        } else if !s.command.key(key, ctrl, shift) && !ctrl {
            self.command_block_type(event.text.as_deref().unwrap_or(""));
        } else {
            s.active_suggestion = 0;
        }
    }
    /// Characters typed into the command box (`StringUtil.isAllowedChatCharacter`).
    pub(super) fn command_block_type(&mut self, typed: &str) {
        let allowed: String = typed
            .chars()
            .filter(|&c| c != '\u{a7}' && c >= ' ' && c != '\u{7f}')
            .collect();
        if let Some(s) = self.command_block_screen.as_mut()
            && !allowed.is_empty()
        {
            s.command.insert_text(&allowed);
            s.active_suggestion = 0;
        }
    }
    /// The edit screen's Done: a server's client sends the packet, the
    /// window's own world applies it (`handleSetCommandBlock`).
    fn set_command_block(&mut self, s: &CommandBlockScreen) {
        if !self.can_use_game_master_blocks() {
            self.system_message(Text::translate("advMode.notAllowed", &[]));
            return;
        }
        let edit = CommandBlockEdit {
            pos: s.pos,
            command: s.command.value.clone(),
            track_output: s.track_output,
            mode: s.mode,
            conditional: s.conditional,
            auto: s.auto,
        };
        if self.remote.is_some() {
            self.send(S::SetCommandBlock(play::SetCommandBlock {
                pos: [edit.pos.0, edit.pos.1, edit.pos.2],
                command: edit.command,
                mode: edit.mode.ordinal(),
                flags: i8::from(edit.track_output)
                    | (i8::from(edit.conditional) << 1)
                    | (i8::from(edit.auto) << 2),
            }));
        } else {
            self.apply_command_block(&edit);
        }
    }
    /// `ServerGamePacketListenerImpl.handleSetCommandBlock` for a guest: the
    /// block is edited only by a creative player with game master commands.
    pub(super) fn lan_set_command_block(
        &mut self,
        host: &mut LanHost,
        conn: u32,
        p: play::SetCommandBlock,
    ) {
        let Some(g) = host.hub.guest(conn) else {
            return;
        };
        let allowed = g.creative() && g.permission >= 2;
        let edit = CommandBlockEdit {
            pos: (p.pos[0], p.pos[1], p.pos[2]),
            command: p.command,
            track_output: p.flags & 1 != 0,
            mode: Mode::from_ordinal(p.mode),
            conditional: p.flags & 2 != 0,
            auto: p.flags & 4 != 0,
        };
        self.as_guest(host, conn, |game| {
            if allowed {
                game.apply_command_block(&edit);
                // BaseCommandBlock.onUpdated: the clients get the new command.
                game.mark_block_entity_updated(edit.pos);
            } else {
                game.system_message(Text::translate("advMode.notAllowed", &[]));
            }
        });
    }
    /// What `handleSetCommandBlock` does once the player may edit the block.
    fn apply_command_block(&mut self, s: &CommandBlockEdit) {
        let pos = s.pos;
        let registry = self.pack.assets.registry;
        let Some(current) = self.block_state_at(pos) else {
            return;
        };
        let Some(old_mode) = Mode::of_block(&current.name) else {
            return;
        };
        if self.command_block(pos).is_none() {
            return;
        }
        // The mode is the block, the conditional flag its state; the block
        // entity stays.
        let mut wanted = current.clone();
        wanted.name = s.mode.block().to_owned();
        wanted
            .properties
            .insert("conditional".into(), s.conditional.to_string());
        if let Ok(id) = registry.resolve(&wanted)
            && wanted != *current
        {
            let entity = self.world.block_entities.take(&pos);
            let at = BlockPos::new(pos.0, pos.1, pos.2);
            self.with_level(|b, level, ticks| {
                b.set_block(level, ticks, at, id, flags::UPDATE_CLIENTS)
            });
            if let Some(entity) = entity {
                self.world.block_entities.put(pos, entity);
            }
            let _ = self.process_level_events();
        }
        let command = s.command.clone();
        let Some(c) = command_block_mut(&mut self.world, pos) else {
            return;
        };
        c.set_command(&command);
        c.track_output = s.track_output;
        if !s.track_output {
            c.last_output = None;
        }
        // CommandBlockEntity.setAutomatic, then onModeSwitch.
        let (was_auto, powered) = (c.auto, c.powered);
        c.auto = s.auto;
        if !was_auto && s.auto && !powered && s.mode != Mode::Sequence {
            self.schedule_command_block_tick(pos);
        }
        if old_mode != s.mode && s.mode == Mode::Auto && (powered || s.auto) {
            self.schedule_command_block_tick(pos);
        }
        if !command.is_empty() {
            let key = if self.ui.rules.bool("command_blocks_work") {
                "advMode.setCommand.success"
            } else {
                "advMode.setCommand.disabled"
            };
            self.system_message(Text::translate(key, &[Text::literal(command)]));
        }
    }
}
