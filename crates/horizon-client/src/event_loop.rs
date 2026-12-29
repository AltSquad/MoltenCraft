//! The game's event loop. On Android it runs on the activity `android_main` was given
//! (`horizon-android`), which has to be handed to winit before the loop is built.

use winit::event_loop::EventLoop;

/// The activity `android_main` was started with.
#[cfg(target_os = "android")]
pub static ANDROID_APP: std::sync::OnceLock<winit::platform::android::activity::AndroidApp> =
    std::sync::OnceLock::new();

pub fn new() -> Result<EventLoop<()>, winit::error::EventLoopError> {
    #[allow(unused_mut)]
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "android")]
    if let Some(app) = ANDROID_APP.get() {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        builder.with_android_app(app.clone());
    }
    builder.build()
}

/// The game's command line: the process's, or on Android, which starts the game with none,
/// the words of `args.txt` in the game folder.
pub fn args() -> Vec<String> {
    #[cfg(target_os = "android")]
    return std::fs::read_to_string("args.txt")
        .map(|text| text.split_whitespace().map(str::to_owned).collect())
        .unwrap_or_default();
    #[cfg(not(target_os = "android"))]
    std::env::args().skip(1).collect()
}

/// What Android's soft keyboard typed, in order (`crates/horizon-android`'s JNI takes it from
/// Java, where a NativeActivity's input queue would lose text with no key code).
#[derive(Debug)]
pub enum Typed {
    Text(String),
    Backspace,
    Enter,
}

static TYPED: std::sync::Mutex<Vec<Typed>> = std::sync::Mutex::new(Vec::new());
/// Shows or hides the soft keyboard; set on Android.
pub static KEYBOARD: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();

pub fn push_typed(typed: Typed) {
    TYPED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(typed);
}

pub fn take_typed() -> Vec<Typed> {
    std::mem::take(&mut *TYPED.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// Opens the device's picker for a skin image; set on Android.
pub static PICK_SKIN: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
static PICKED: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());

/// Opens a web page / puts text on the clipboard; set on Android.
pub static OPEN_URL: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();
pub static COPY_TEXT: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

pub fn open_url(url: &str) {
    if let Some(open) = OPEN_URL.get() {
        open(url);
    }
}

pub fn copy_text(text: &str) {
    if let Some(copy) = COPY_TEXT.get() {
        copy(text);
    }
}

/// Triggers a short haptic pulse in milliseconds; set on Android, no-op elsewhere.
pub static VIBRATE: std::sync::OnceLock<fn(u32)> = std::sync::OnceLock::new();

pub fn vibrate(ms: u32) {
    if ms > 0
        && let Some(pulse) = VIBRATE.get()
    {
        pulse(ms);
    }
}

/// Asks for a player name in Android's own dialog (the current one filled in); set on Android.
pub static ASK_NAME: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();
static NAMES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn ask_name(current: &str) {
    if let Some(ask) = ASK_NAME.get() {
        ask(current);
    }
}

/// A name the dialog gave back.
pub fn push_name(name: String) {
    NAMES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(name);
}

pub fn take_names() -> Vec<String> {
    std::mem::take(&mut *NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

pub fn pick_skin() {
    if let Some(pick) = PICK_SKIN.get() {
        pick();
    }
}

/// A skin image the picker returned (its file's bytes).
pub fn push_picked(bytes: Vec<u8>) {
    PICKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push(bytes);
}

pub fn take_picked() -> Vec<Vec<u8>> {
    std::mem::take(&mut *PICKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

pub fn set_keyboard(show: bool) {
    if let Some(keyboard) = KEYBOARD.get() {
        keyboard(show);
    }
}

/// Outcome of importing a mod, shader pack, or resource pack via the Android file picker.
#[derive(Clone, Debug)]
pub struct ImportResult {
    pub kind: u8,
    pub filename: String,
    pub ok: bool,
    pub error: String,
}

/// Opens the device's file picker to import a mod/shader/resource pack into `dest_dir`; set on Android.
pub static IMPORT_FILE: std::sync::OnceLock<fn(u8, &str)> = std::sync::OnceLock::new();
static IMPORT_RESULTS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::VecDeque<ImportResult>>,
> = std::sync::OnceLock::new();

fn import_results() -> &'static std::sync::Mutex<std::collections::VecDeque<ImportResult>> {
    IMPORT_RESULTS.get_or_init(|| std::sync::Mutex::new(std::collections::VecDeque::new()))
}

/// Triggers the platform file importer. Returns `true` if handled (Android), `false` on desktop.
pub fn import_file(kind: u8, dest_dir: &str) -> bool {
    if let Some(import) = IMPORT_FILE.get() {
        import(kind, dest_dir);
        true
    } else {
        false
    }
}

/// Records the result of an Android file import (called from JNI).
pub fn push_import_result(res: ImportResult) {
    import_results()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push_back(res);
}

/// Pops the next completed import result, if any.
pub fn take_import_result() -> Option<ImportResult> {
    import_results()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .pop_front()
}
