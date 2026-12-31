//! MoltenCraft (Horizon 26.4.1) on Android: the `cdylib` (`libhorizon-26.4.1.so`)
//! loaded by `cat.narezany.horizon.HorizonActivity`.
//!
//! Bridges Android lifecycle, logcat output, safe-area insets, display density,
//! Monet accent color, and setup actions into upstream `horizon-client-render`
//! (`ore_ui`, `android_runtime`, `android_gamepad`) and launches `horizon_game::main()`.
#![cfg_attr(not(target_os = "android"), allow(dead_code))]

use std::sync::atomic::{AtomicI32, Ordering};

#[cfg(target_os = "android")]
mod setup;

/// Pending action from the Android Ore UI setup overlay:
/// `0 = cancel`, `1 = retry`, `2 = toggle fast load`, `3 = start`, `-1 = none`.
static SETUP_ACTION: AtomicI32 = AtomicI32::new(-1);

/// Takes any pending setup overlay button action.
pub fn take_setup_action() -> Option<i32> {
    let action = SETUP_ACTION.swap(-1, Ordering::SeqCst);
    (action >= 0).then_some(action)
}

/// Active input mode from upstream `horizon_client_render::android_runtime`.
pub fn active_input_mode() -> horizon_client_render::android_gamepad::InputMode {
    horizon_client_render::android_runtime::active_input()
}

/// Configured input mode from upstream `horizon_client_render::android_runtime`.
pub fn configured_input_mode() -> horizon_client_render::android_gamepad::InputMode {
    horizon_client_render::android_runtime::input_mode()
}

#[cfg(target_os = "android")]
mod android_entry {
    use super::{SETUP_ACTION, setup};
    use std::ffi::{CString, c_char, c_int};
    use std::io::{BufRead, BufReader};
    use std::os::fd::{FromRawFd, OwnedFd};
    use std::sync::OnceLock;
    use std::sync::atomic::Ordering;
    use winit::platform::android::activity::AndroidApp;

    /// The VM and `HorizonActivity` global reference as provided by `AndroidApp`.
    static JAVA: OnceLock<(usize, usize)> = OnceLock::new();

    /// Sets process environment variables for `horizon-prepare`'s Java subprocesses
    /// before the game threads start.
    pub(crate) fn set_env(vars: &[(&str, String)]) {
        for (key, value) in vars {
            // SAFETY: called during single-purpose setup before the game starts.
            unsafe { std::env::set_var(key, value) };
        }
    }

    /// Calls a void method of `HorizonActivity` with zero arguments or one `String`.
    fn call_activity(name: &str, signature: &str, text: Option<&str>) {
        let Some(&(vm, activity)) = JAVA.get() else {
            return;
        };
        // SAFETY: process-lifetime JavaVM pointer from AndroidApp.
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm as *mut jni::sys::JavaVM) }) else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return;
        };
        // SAFETY: global reference held by NativeActivity for its lifetime.
        let activity = unsafe { jni::objects::JObject::from_raw(activity as jni::sys::jobject) };
        let arg = match text.map(|t| env.new_string(t)) {
            Some(Ok(s)) => Some(s),
            Some(Err(_)) => return,
            None => None,
        };
        let args: Vec<jni::objects::JValue> = arg
            .iter()
            .map(|s| jni::objects::JValue::Object(s.as_ref()))
            .collect();
        if env.call_method(&activity, name, signature, &args).is_err() {
            let _ = env.exception_clear();
            log::warn!("Horizon: HorizonActivity.{name} failed");
        }
    }

    /// `HorizonActivity.showStatus(String)`: Ore UI setup status message.
    pub(crate) fn show_status(text: &str) {
        call_activity("showStatus", "(Ljava/lang/String;)V", Some(text));
    }

    /// `HorizonActivity.showProgress(String, int, int, boolean, boolean)`.
    pub(crate) fn show_progress(
        text: &str,
        done: usize,
        total: usize,
        show_cancel: bool,
        show_retry: bool,
    ) {
        let Some(&(vm, activity)) = JAVA.get() else {
            return;
        };
        // SAFETY: process-lifetime JavaVM pointer from AndroidApp.
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm as *mut jni::sys::JavaVM) }) else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return;
        };
        // SAFETY: global reference held by NativeActivity for its lifetime.
        let activity = unsafe { jni::objects::JObject::from_raw(activity as jni::sys::jobject) };
        let Ok(jtext) = env.new_string(text) else {
            return;
        };
        let done = done.min(i32::MAX as usize) as jni::sys::jint;
        let total = total.min(i32::MAX as usize) as jni::sys::jint;
        if env
            .call_method(
                &activity,
                "showProgress",
                "(Ljava/lang/String;IIZZ)V",
                &[
                    jni::objects::JValue::Object(jtext.as_ref()),
                    jni::objects::JValue::Int(done),
                    jni::objects::JValue::Int(total),
                    jni::objects::JValue::Bool(u8::from(show_cancel)),
                    jni::objects::JValue::Bool(u8::from(show_retry)),
                ],
            )
            .is_err()
        {
            let _ = env.exception_clear();
            log::warn!("Horizon: HorizonActivity.showProgress failed");
        }
    }

    /// `HorizonActivity.showProgressExt(String, int, int, boolean, boolean, boolean, int, String)`:
    /// Ore UI setup card with progress bar, Fast Load toggle, and task logs payload
    /// (`name\x1fstatus\x1flogs` separated by `\x1e`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn show_progress_ext(
        text: &str,
        done: i32,
        total: i32,
        show_cancel: bool,
        show_retry: bool,
        fast_load: bool,
        auto_lanes: usize,
        tasks_payload: &str,
    ) {
        let Some(&(vm, activity)) = JAVA.get() else {
            return;
        };
        // SAFETY: process-lifetime JavaVM pointer from AndroidApp.
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm as *mut jni::sys::JavaVM) }) else {
            return;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return;
        };
        // SAFETY: global reference held by NativeActivity for its lifetime.
        let activity = unsafe { jni::objects::JObject::from_raw(activity as jni::sys::jobject) };
        let Ok(jtext) = env.new_string(text) else {
            return;
        };
        let Ok(jtasks) = env.new_string(tasks_payload) else {
            return;
        };
        let done = done as jni::sys::jint;
        let total = total as jni::sys::jint;
        let lanes = auto_lanes.min(i32::MAX as usize) as jni::sys::jint;
        if env
            .call_method(
                &activity,
                "showProgressExt",
                "(Ljava/lang/String;IIZZZILjava/lang/String;)V",
                &[
                    jni::objects::JValue::Object(jtext.as_ref()),
                    jni::objects::JValue::Int(done),
                    jni::objects::JValue::Int(total),
                    jni::objects::JValue::Bool(u8::from(show_cancel)),
                    jni::objects::JValue::Bool(u8::from(show_retry)),
                    jni::objects::JValue::Bool(u8::from(fast_load)),
                    jni::objects::JValue::Int(lanes),
                    jni::objects::JValue::Object(jtasks.as_ref()),
                ],
            )
            .is_err()
        {
            let _ = env.exception_clear();
            log::warn!("Horizon: HorizonActivity.showProgressExt failed");
        }
    }

    /// `HorizonActivity.allFilesAccess()Z`: whether the app may read `/sdcard/MoltenCraft`.
    pub(crate) fn all_files_access() -> bool {
        let Some(&(vm, activity)) = JAVA.get() else {
            return false;
        };
        // SAFETY: process-lifetime JavaVM pointer from AndroidApp.
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(vm as *mut jni::sys::JavaVM) }) else {
            return false;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return false;
        };
        // SAFETY: global reference held by NativeActivity for its lifetime.
        let activity = unsafe { jni::objects::JObject::from_raw(activity as jni::sys::jobject) };
        match env
            .call_method(&activity, "allFilesAccess", "()Z", &[])
            .and_then(|v| v.z())
        {
            Ok(granted) => granted,
            Err(_) => {
                let _ = env.exception_clear();
                false
            }
        }
    }

    /// `HorizonActivity.askAllFilesAccess()V`: opens Android's all-files permission screen.
    pub(crate) fn ask_all_files_access() {
        call_activity("askAllFilesAccess", "()V", None);
    }

    /// `HorizonActivity.restart()V`: dismisses the overlay and relaunches the app.
    pub(crate) fn restart() {
        call_activity("restart", "()V", None);
    }

    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(prio: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    fn logcat_info(msg: &str) {
        let tag = c"horizon";
        let text = CString::new(msg.replace('\0', " ")).unwrap_or_default();
        // SAFETY: both strings are NUL-terminated and live for the call. 4 = ANDROID_LOG_INFO.
        unsafe { __android_log_write(4, tag.as_ptr(), text.as_ptr()) };
    }

    /// Redirects stdout and stderr into Android logcat under tag `horizon`.
    fn forward_output() {
        let mut fds = [0 as c_int; 2];
        // SAFETY: fresh pipe replacing fds 1 and 2; read end is owned by the logcat thread below.
        unsafe {
            if libc::pipe(fds.as_mut_ptr()) != 0 {
                return;
            }
            libc::dup2(fds[1], 1);
            libc::dup2(fds[1], 2);
            libc::close(fds[1]);
        }
        // SAFETY: fds[0] is uniquely owned here.
        let read = unsafe { OwnedFd::from_raw_fd(fds[0]) };
        let _ = std::thread::Builder::new()
            .name("logcat".into())
            .spawn(move || {
                for line in BufReader::new(std::fs::File::from(read)).lines() {
                    let Ok(line) = line else { break };
                    logcat_info(&line);
                }
            });
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeInsets(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        left: jni::sys::jint,
        top: jni::sys::jint,
        right: jni::sys::jint,
        bottom: jni::sys::jint,
        ime_bottom: jni::sys::jint,
    ) {
        horizon_client_render::ore_ui::set_safe_insets_px(left, top, right, bottom, ime_bottom);
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeDensity(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        dpi: jni::sys::jfloat,
    ) {
        horizon_client_render::ore_ui::set_screen_density(dpi);
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeMonetColor(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        argb: jni::sys::jint,
    ) {
        horizon_client_render::ore_ui::set_system_accent_argb(argb as u32);
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeSetupAction(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        action: jni::sys::jint,
    ) {
        SETUP_ACTION.store(action, Ordering::SeqCst);
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeText(
        mut env: jni::JNIEnv,
        _: jni::objects::JClass,
        text: jni::objects::JString,
    ) {
        if let Ok(s) = env.get_string(&text) {
            let value: String = s.into();
            logcat_info(&format!("nativeText ({} chars)", value.chars().count()));
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeKey(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        code: jni::sys::jint,
    ) {
        horizon_client_render::android_runtime::note_input(
            horizon_client_render::android_gamepad::InputMode::Touch,
        );
        logcat_info(&format!("nativeKey ({code})"));
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeSkin(
        env: jni::JNIEnv,
        _: jni::objects::JClass,
        bytes: jni::objects::JByteArray,
    ) {
        if let Ok(data) = env.convert_byte_array(&bytes) {
            logcat_info(&format!("nativeSkin ({} bytes)", data.len()));
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeChoice(
        _: jni::JNIEnv,
        _: jni::objects::JClass,
        choice: jni::sys::jint,
    ) {
        logcat_info(&format!("nativeChoice ({choice})"));
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeName(
        mut env: jni::JNIEnv,
        _: jni::objects::JClass,
        name: jni::objects::JString,
    ) {
        if let Ok(s) = env.get_string(&name) {
            let value: String = s.into();
            logcat_info(&format!("nativeName ({value})"));
        }
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_cat_narezany_horizon_HorizonActivity_nativeImportResult(
        mut env: jni::JNIEnv,
        _: jni::objects::JClass,
        kind: jni::sys::jint,
        filename: jni::objects::JString,
        ok: jni::sys::jboolean,
        _error: jni::objects::JString,
    ) {
        let name = env
            .get_string(&filename)
            .map(String::from)
            .unwrap_or_default();
        logcat_info(&format!("nativeImportResult kind={kind} file={name} ok={ok}"));
    }

    #[unsafe(no_mangle)]
    fn android_main(app: AndroidApp) {
        forward_output();
        let home = app
            .internal_data_path()
            .or_else(|| app.external_data_path())
            .unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp/horizon"));
        let _ = std::fs::create_dir_all(&home);
        let _ = std::env::set_current_dir(&home);
        // SAFETY: runs before any worker threads read environment variables.
        unsafe {
            std::env::set_var("HORIZON_HOME", &home);
            std::env::set_var("HORIZON_NO_DISCORD", "1");
            std::env::set_var("HORIZON_GPU_CULL", "shader");
            for line in std::fs::read_to_string("env.txt").unwrap_or_default().lines() {
                if let Some((key, value)) = line.trim().split_once('=') {
                    std::env::set_var(key.trim(), value.trim());
                }
            }
        }
        let _ = JAVA.set((app.vm_as_ptr() as usize, app.activity_as_ptr() as usize));
        // Reset active input runtime to Auto on launch.
        horizon_client_render::android_runtime::configure_input(
            horizon_client_render::android_gamepad::InputMode::Auto,
        );
        logcat_info(&format!("MoltenCraft 26.4.1 engine starting ({})", home.display()));
        if !setup::prepared(&home) {
            setup::run(&app, &home, show_status, restart);
            std::process::exit(0);
        }
        horizon_client::entry::set_args(Vec::new());
        horizon_client::entry::set_android_app(app);
        horizon_game::run_main(|| {
            std::hint::black_box(&horizon_game::GAME_IDENTITY);
            horizon_game::main();
        });
        std::process::exit(0);
    }
}
