//! Android's own keyboard: shown while a text field has focus, its text typed into the game
//! as the keyboard's key presses would be (`horizon_client::event_loop::take_typed`).
use super::{Game, Screen};
use horizon_client::event_loop::{self, Typed};
use winit::{
    application::ApplicationHandler,
    event::{DeviceId, ElementState, KeyEvent, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::{Key, KeyCode, NamedKey, PhysicalKey},
    window::WindowId,
};

impl Game<'_> {
    /// A text field has the keyboard: chat, a sign, a book, the search boxes, the anvil's
    /// name, a command block, dialogs, world options / LAN port, game rules, and the title
    /// screens' fields.
    fn text_field_focused(&mut self) -> bool {
        self.screen == Screen::Chat
            || self.sign_edit.is_some()
            || self.book.is_some()
            || self.screen == Screen::CommandBlock
            || (self.screen == Screen::Creative
                && self.creative_screen.tab().search
                && self.creative_screen.search.focused)
            || (self.screen == Screen::Options && self.ui.options.typing())
            || (self.screen == Screen::WorldOptions && self.world_options_typing())
            || self.dialog_typing()
            || self.recipe_search_focused()
            || self.mod_browser_typing()
            || self.station_typing()
            || self.title.as_mut().is_some_and(|t| t.focused_field().is_some())
    }

    /// Each loop iteration: a tap that leaves a text field focused opens the keyboard (again,
    /// if it was closed), opening chat from touch auto-opens the keyboard once, a field losing
    /// focus closes it, and what it typed reaches the game.
    /// A field focused by itself (the world list's search) waits for a tap.
    pub(super) fn soft_keyboard_frame(&mut self, event_loop: &ActiveEventLoop) {
        thread_local! {
            static WAS_CHAT_OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        }
        let chat_open = self.screen == Screen::Chat && self.title.is_none();
        let chat_just_opened = chat_open && !WAS_CHAT_OPEN.replace(chat_open);
        let focused = self.text_field_focused();
        let tapped = std::mem::take(&mut self.touch.tapped);
        if focused && (tapped || (self.touch_active() && chat_just_opened)) {
            self.touch.keyboard = true;
            event_loop::set_keyboard(true);
        } else if !focused && self.touch.keyboard {
            self.touch.keyboard = false;
            event_loop::set_keyboard(false);
        }
        for bytes in event_loop::take_picked() {
            self.wardrobe_add(&bytes);
        }
        let typed = event_loop::take_typed();
        let (Some(window), Some(device)) = (self.window.as_ref().map(|w| w.id()), self.touch.device)
        else {
            return;
        };
        for input in typed {
            match input {
                Typed::Text(text) => {
                    for c in text.chars() {
                        let text: winit::keyboard::SmolStr = c.to_string().into();
                        let key = Key::Character(text.clone());
                        self.type_key(event_loop, window, device, key_code(c), key, Some(text));
                    }
                }
                Typed::Backspace => {
                    let key = Key::Named(NamedKey::Backspace);
                    self.type_key(event_loop, window, device, KeyCode::Backspace, key, None);
                }
                Typed::Enter => {
                    let key = Key::Named(NamedKey::Enter);
                    self.type_key(event_loop, window, device, KeyCode::Enter, key, None);
                }
            }
        }
    }

    fn type_key(
        &mut self,
        event_loop: &ActiveEventLoop,
        window: WindowId,
        device_id: DeviceId,
        code: KeyCode,
        key: Key,
        text: Option<winit::keyboard::SmolStr>,
    ) {
        for state in [ElementState::Pressed, ElementState::Released] {
            let text = (state == ElementState::Pressed).then(|| text.clone()).flatten();
            let event = KeyEvent::synthetic(PhysicalKey::Code(code), key.clone(), text, state);
            self.window_event(
                event_loop,
                window,
                WindowEvent::KeyboardInput {
                    device_id,
                    event,
                    is_synthetic: true,
                },
            );
        }
    }
}

/// The key a US keyboard would type `c` with; other characters on a key no binding uses.
fn key_code(c: char) -> KeyCode {
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA,
        KeyCode::KeyB,
        KeyCode::KeyC,
        KeyCode::KeyD,
        KeyCode::KeyE,
        KeyCode::KeyF,
        KeyCode::KeyG,
        KeyCode::KeyH,
        KeyCode::KeyI,
        KeyCode::KeyJ,
        KeyCode::KeyK,
        KeyCode::KeyL,
        KeyCode::KeyM,
        KeyCode::KeyN,
        KeyCode::KeyO,
        KeyCode::KeyP,
        KeyCode::KeyQ,
        KeyCode::KeyR,
        KeyCode::KeyS,
        KeyCode::KeyT,
        KeyCode::KeyU,
        KeyCode::KeyV,
        KeyCode::KeyW,
        KeyCode::KeyX,
        KeyCode::KeyY,
        KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        KeyCode::Digit0,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    match c {
        'a'..='z' => LETTERS[(c as u8 - b'a') as usize],
        'A'..='Z' => LETTERS[(c as u8 - b'A') as usize],
        '0'..='9' => DIGITS[(c as u8 - b'0') as usize],
        ' ' => KeyCode::Space,
        _ => KeyCode::F24,
    }
}
