//! MoltenCraft (Horizon 26.4.1) on Android: on-device resource preparation from the player's
//! own copy of Minecraft: Java Edition 26.4.1 when `.local/horizon-client/26.4.1` is not yet
//! prepared. Runs before the game's event loop, driving the Bedrock Ore UI setup overlay on
//! `HorizonActivity`, and relaunches the app once preparation completes.
//!
//! Uses Zalith Launcher 2's OpenJDK 25 runtime from the APK (`assets/jre/*.tar.xz`), the
//! 26.4.1 exporter kit from `engines/26.4.1/prepare.zip` in app data, and `libhorizonjava.so` /
//! `libhorizonjavac.so` in the APK's native library directory.

use crate::android_entry::{
    all_files_access, ask_all_files_access, set_env, show_progress, show_progress_ext,
};
use std::ffi::CString;
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};

/// The pinned Minecraft version for this engine.
const VERSION: &str = "26.4.1";
/// Prepared resources directory relative to `HORIZON_HOME`.
const RESOURCES: &str = ".local/horizon-client/26.4.1";
/// Engine-specific 26.4.1 prepare kit downloaded by the launcher into app data.
const PREPARE_KIT: &str = "engines/26.4.1/prepare.zip";
/// Private Minecraft directory inside `HORIZON_HOME`.
const MINECRAFT: &str = "minecraft";
/// Primary user-accessible Minecraft folder on external storage.
const PUBLIC: &str = "/sdcard/MoltenCraft/minecraft";
/// Legacy storage folder kept for backwards compatibility.
const LEGACY_PUBLIC: &str = "/sdcard/MargyMC/minecraft";

#[derive(Clone, Default, PartialEq, Eq)]
struct TaskSlot {
    name: String,
    status: String,
    lines: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq)]
struct SetupState {
    text: String,
    done: Option<bool>,
    progress_done: usize,
    progress_total: usize,
    tasks: Vec<TaskSlot>,
}

impl SetupState {
    fn record_task(&mut self, name: &str, status: &str, line: &str) {
        let slot = if let Some(s) = self.tasks.iter_mut().find(|t| t.name == name) {
            s
        } else {
            self.tasks.push(TaskSlot {
                name: name.to_owned(),
                status: status.to_owned(),
                lines: Vec::new(),
            });
            self.tasks.last_mut().unwrap()
        };
        slot.status = status.to_owned();
        let clean = line.replace(['\x1e', '\x1f'], " ");
        if !clean.is_empty() && slot.lines.last().map(String::as_str) != Some(clean.as_str()) {
            slot.lines.push(clean);
            if slot.lines.len() > 16 {
                let excess = slot.lines.len() - 16;
                slot.lines.drain(0..excess);
            }
        }
    }

    fn encode_tasks(&self) -> String {
        let mut out = String::new();
        for (i, t) in self.tasks.iter().enumerate() {
            if i > 0 {
                out.push('\x1e');
            }
            out.push_str(&t.name.replace(['\x1e', '\x1f'], " "));
            out.push('\x1f');
            out.push_str(&t.status);
            out.push('\x1f');
            out.push_str(&t.lines.join("\n"));
        }
        out
    }
}

/// Auto-detects optimal parallel lane count (`1..=3`) from `/proc/meminfo` and CPU cores.
fn detect_optimal_lanes() -> usize {
    let ram_mb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            text.lines()
                .find(|l| l.starts_with("MemTotal:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|kb| kb.parse::<u64>().ok())
                .map(|kb| kb / 1024)
        })
        .unwrap_or(4096);
    let cores = std::thread::available_parallelism()
        .map(NonZeroUsize::get)
        .unwrap_or(2);
    if ram_mb >= 6144 && cores >= 4 {
        3
    } else if ram_mb >= 4096 && cores >= 2 {
        2
    } else {
        1
    }
}

/// Returns `true` when 26.4.1 resources have already been prepared in `home`.
pub fn prepared(home: &Path) -> bool {
    home.join(RESOURCES).join("horizon-resources.json").is_file()
}

/// Runs the pre-launch card and on-device resource preparation, calling `restart` on success.
pub fn run(app: &AndroidApp, home: &Path, status: fn(&str), restart: fn()) {
    app.poll_events(Some(Duration::ZERO), |_| {});
    if let Ok(mut iter) = app.input_events_iter() {
        while iter.next(|_| InputStatus::Handled) {}
    }
    let shared = Arc::new(Mutex::new(SetupState::default()));
    let auto_lanes = detect_optimal_lanes();
    let fast_load = Arc::new(AtomicBool::new(auto_lanes > 1));
    let cancelled = Arc::new(AtomicBool::new(false));
    let library = library_dir();
    let assets = app.asset_manager();
    // Read JRE archives from the APK on the AndroidApp thread.
    let read_asset = |name: &str| -> Option<Vec<u8>> {
        let name = CString::new(name).ok()?;
        let mut asset = assets.open(&name)?;
        let mut bytes = Vec::new();
        asset.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    let jre = home.join("jre");

    let spawn_worker = |archives: Vec<Option<Vec<u8>>>| {
        let shared = shared.clone();
        let fast_load = fast_load.clone();
        let cancelled = cancelled.clone();
        let home = home.to_path_buf();
        let jre = jre.clone();
        let library = library.clone();
        let set_text = {
            let shared = shared.clone();
            move |text: &str| {
                if let Ok(mut s) = shared.lock() {
                    s.text = text.to_owned();
                }
            }
        };
        let set_progress = {
            let shared = shared.clone();
            move |done: usize, total: usize| {
                if let Ok(mut s) = shared.lock() {
                    s.progress_done = done;
                    s.progress_total = total;
                }
            }
        };
        let task_log = {
            let shared = shared.clone();
            move |task: &str, state: &str, line: &str| {
                log::info!("Prepare [{task} / {state}]: {line}");
                if let Ok(mut s) = shared.lock() {
                    s.record_task(task, state, line);
                }
            }
        };
        std::thread::Builder::new()
            .name("Prepare-26.4.1".into())
            .spawn(move || {
                let log = |text: &str| {
                    log::info!("Prepare: {text}");
                    set_text(text);
                };
                let result = setup(
                    &home,
                    &jre,
                    archives,
                    library,
                    &log,
                    &set_progress,
                    &fast_load,
                    &cancelled,
                    &task_log,
                );
                if let Err(e) = &result {
                    log::error!("Prepare failed: {e}");
                    set_progress(0, 0);
                    set_text(&format!("Preparing failed:\n{e}"));
                }
                if let Ok(mut s) = shared.lock() {
                    s.done = Some(result.is_ok());
                }
            })
    };

    let mut started = false;
    let mut shown: Option<(SetupState, bool, bool, bool, bool)> = None;
    loop {
        let mut destroyed = false;
        app.poll_events(Some(Duration::from_millis(200)), |event| {
            if let PollEvent::Main(MainEvent::Destroy) = event {
                destroyed = true;
            }
        });
        if let Ok(mut iter) = app.input_events_iter() {
            while iter.next(|_| InputStatus::Handled) {}
        }
        if destroyed {
            cancelled.store(true, Ordering::SeqCst);
            return;
        }
        if let Some(action) = crate::take_setup_action() {
            match action {
                0 => {
                    log::info!("Prepare: cancelled by player");
                    cancelled.store(true, Ordering::SeqCst);
                    return;
                }
                1 => {
                    let retry_done = shared.lock().map(|s| s.done).unwrap_or(None);
                    if started && retry_done == Some(false) {
                        cancelled.store(false, Ordering::SeqCst);
                        if let Ok(mut s) = shared.lock() {
                            s.done = None;
                            s.progress_done = 0;
                            s.progress_total = 0;
                            s.tasks.clear();
                            s.text = "Retrying...".to_owned();
                        }
                        let retry_archives = if !jre.join("release").is_file() {
                            ["jre/universal.tar.xz", "jre/bin-arm64.tar.xz"]
                                .into_iter()
                                .map(&read_asset)
                                .collect()
                        } else {
                            Vec::new()
                        };
                        if spawn_worker(retry_archives).is_err() {
                            show_progress("Could not restart preparing.", 0, 0, true, false);
                            return;
                        }
                    }
                }
                2 => {
                    let prev = fast_load.load(Ordering::Relaxed);
                    fast_load.store(!prev, Ordering::Relaxed);
                    log::info!("Prepare: fast loading toggled to {}", !prev);
                }
                3 => {
                    if !started {
                        started = true;
                        let mut initial_archives = Vec::new();
                        if !jre.join("release").is_file() {
                            if let Ok(mut s) = shared.lock() {
                                s.text = "Unpacking Java runtime...".to_owned();
                                s.record_task(
                                    "Java Runtime",
                                    "running",
                                    "Unpacking Java runtime archives...",
                                );
                            }
                            let _ = status;
                            show_progress_ext(
                                "Unpacking Java runtime...",
                                0,
                                0,
                                true,
                                false,
                                fast_load.load(Ordering::Relaxed),
                                auto_lanes,
                                "Java Runtime\x1frunning\x1fUnpacking Java runtime archives...",
                            );
                            for name in ["jre/universal.tar.xz", "jre/bin-arm64.tar.xz"] {
                                initial_archives.push(read_asset(name));
                            }
                        } else if let Ok(mut s) = shared.lock() {
                            s.text = "Starting resource preparation...".to_owned();
                        }
                        if spawn_worker(initial_archives).is_err() {
                            show_progress("Could not start preparing.", 0, 0, true, false);
                            return;
                        }
                    }
                }
                _ => {}
            }
        }
        let state = shared
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|e| e.into_inner().clone());
        let (show_cancel, show_retry) = if !started {
            (true, false)
        } else {
            match state.done {
                Some(true) => (false, false),
                Some(false) => (true, true),
                None => (true, false),
            }
        };
        let fast_now = fast_load.load(Ordering::Relaxed);
        let next = (state.clone(), started, show_cancel, show_retry, fast_now);
        if shown.as_ref() != Some(&next) {
            if !started {
                let prelaunch_text = format!(
                    "MoltenCraft prepares Minecraft {VERSION} data once on this device.\n\nChoose loading mode below, then tap Start Setup."
                );
                show_progress_ext(
                    &prelaunch_text,
                    -1,
                    -1,
                    true,
                    false,
                    fast_now,
                    auto_lanes,
                    "",
                );
            } else {
                let tasks_payload = state.encode_tasks();
                show_progress_ext(
                    &state.text,
                    state.progress_done.min(i32::MAX as usize) as i32,
                    state.progress_total.min(i32::MAX as usize) as i32,
                    show_cancel,
                    show_retry,
                    fast_now,
                    auto_lanes,
                    &tasks_payload,
                );
            }
            shown = Some(next);
        }
        if started {
            match state.done {
                Some(true) => {
                    show_progress("Ready. Starting MoltenCraft...", 1, 1, false, false);
                    std::thread::sleep(Duration::from_millis(800));
                    restart();
                    return;
                }
                Some(false) => {}
                None => {}
            }
        }
    }
}

/// Locates the APK's native library directory containing `libhorizonjava.so` via `/proc/self/maps`.
fn library_dir() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let mut fallback: Option<PathBuf> = None;
    for path in maps
        .lines()
        .filter_map(|line| line.split_whitespace().nth(5))
    {
        if path.ends_with("/libmolten_loader.so")
            || path.ends_with("/libhorizon.so")
            || path.ends_with("/libhorizon-26.4.1.so")
        {
            if let Some(dir) = Path::new(path).parent() {
                if dir.join("libhorizonjava.so").is_file() {
                    return Some(dir.to_path_buf());
                }
                if fallback.is_none() && path.ends_with("/libhorizon.so") {
                    fallback = Some(dir.to_path_buf());
                }
            }
        }
    }
    fallback
}

/// Decompresses an `.xz` archive using pure-Rust `xz4rust` (no C `liblzma` / `STATIC_TLS`).
fn decompress_xz(bytes: &[u8]) -> Result<Vec<u8>, String> {
    // 64 MiB dictionary limit handles OpenJDK .tar.xz archives safely on heap.
    let decoder = xz4rust::XzDecoder::in_heap_with_alloc_dict_size(1 << 20, 64 << 20);
    let buffer = NonZeroUsize::new(1 << 16).expect("non-zero buffer size");
    let mut reader = xz4rust::XzReader::new_with_buffer_size_and_decoder(std::io::Cursor::new(bytes.to_vec()), buffer, decoder);
    let mut out = Vec::new();
    reader
        .read_to_end(&mut out)
        .map_err(|e| format!("Java runtime: {e}"))?;
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
fn setup(
    home: &Path,
    jre: &Path,
    archives: Vec<Option<Vec<u8>>>,
    library: Option<PathBuf>,
    log: &(dyn Fn(&str) + Sync),
    progress: &dyn Fn(usize, usize),
    fast_load: &AtomicBool,
    cancelled: &AtomicBool,
    task_log: &(dyn Fn(&str, &str, &str) + Sync),
) -> Result<(), String> {
    let library = library.ok_or("The app's library folder was not found.")?;
    // 1. Java 25 runtime from APK assets (once).
    if !archives.is_empty() {
        task_log("Java Runtime", "running", "Extracting OpenJDK 25 runtime...");
        let _ = std::fs::remove_dir_all(jre);
        std::fs::create_dir_all(jre).map_err(|e| e.to_string())?;
        let raw_archives: Vec<Vec<u8>> = archives
            .into_iter()
            .map(|a| a.ok_or_else(|| "This build has no Java runtime.".to_owned()))
            .collect::<Result<_, _>>()?;
        let tars: Vec<Vec<u8>> = if fast_load.load(Ordering::Relaxed) && raw_archives.len() > 1 {
            std::thread::scope(|s| {
                let handles: Vec<_> = raw_archives
                    .iter()
                    .enumerate()
                    .map(|(idx, bytes)| {
                        s.spawn(move || {
                            task_log(
                                "Java Runtime",
                                "running",
                                &format!("Decompressing archive {}...", idx + 1),
                            );
                            decompress_xz(bytes)
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| {
                        h.join()
                            .unwrap_or_else(|_| Err("JRE decompress thread panicked".into()))
                    })
                    .collect::<Result<Vec<_>, _>>()
            })?
        } else {
            let mut out = Vec::with_capacity(raw_archives.len());
            for (idx, bytes) in raw_archives.iter().enumerate() {
                task_log(
                    "Java Runtime",
                    "running",
                    &format!("Decompressing archive {}...", idx + 1),
                );
                out.push(decompress_xz(bytes)?);
            }
            out
        };
        for tar in tars {
            tar::Archive::new(tar.as_slice())
                .unpack(jre)
                .map_err(|e| format!("Java runtime: {e}"))?;
        }
        task_log("Java Runtime", "done", "Java 25 runtime ready");
    }

    // 2. Engine-specific 26.4.1 prepare kit from `engines/26.4.1/prepare.zip`.
    log("Unpacking MoltenCraft 26.4.1 exporters...");
    task_log("Setup", "running", "Reading engines/26.4.1/prepare.zip...");
    let kit_path = home.join(PREPARE_KIT);
    let kit = std::fs::read(&kit_path).map_err(|e| {
        format!(
            "Missing 26.4.1 prepare kit at {} ({e}).\n\
             Download or re-install the 26.4.1 engine pack from the version switcher, then tap Retry.",
            kit_path.display()
        )
    })?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(kit))
        .map_err(|e| format!("Invalid 26.4.1 prepare kit: {e}"))?;
    zip.extract(home)
        .map_err(|e| format!("Could not unpack 26.4.1 prepare kit: {e}"))?;

    // 3. Locate the player's own Minecraft: Java Edition 26.4.1 folder.
    let log_seq = |s: &str| {
        log(s);
        task_log("Setup", "running", s);
    };
    let minecraft = find_minecraft(home, &log_seq, progress, cancelled)?;
    task_log("Setup", "done", "Minecraft 26.4.1 files verified");
    progress(0, 0);

    // 4. Configure environment for `horizon-prepare`'s Java subprocesses.
    let server_jar = Some(minecraft.join("server.jar")).filter(|p| p.is_file());
    let cache = home.join("tmp");
    let _ = std::fs::create_dir_all(&cache);
    let path = |name: &str| library.join(name).to_string_lossy().into_owned();
    let ld = format!(
        "{}:{}:{}",
        jre.join("lib/server").display(),
        jre.join("lib").display(),
        library.display()
    );
    let env = [
        ("JAVA_HOME", jre.to_string_lossy().into_owned()),
        ("HORIZON_JAVA", path("libhorizonjava.so")),
        ("HORIZON_JAVAC", path("libhorizonjavac.so")),
        ("LD_LIBRARY_PATH", ld),
        ("TMPDIR", cache.to_string_lossy().into_owned()),
        (
            "JDK_JAVA_OPTIONS",
            format!("-Djava.io.tmpdir={} -Djava.awt.headless=true", cache.display()),
        ),
    ];
    set_env(&env);

    // 5. Run `horizon_prepare::prepare_with_progress`.
    let options = horizon_prepare::Options {
        root: home.to_path_buf(),
        import: true,
        minecraft_dir: Some(minecraft.clone()),
        server_jar,
        java_home: Some(jre.to_path_buf()),
        inputs: horizon_prepare::artifacts::Inputs {
            version_json: None,
            client_jar: None,
            libraries_dir: None,
            assets_dir: None,
            prism_dir: None,
        },
        output: None,
    };
    log("Preparing Minecraft 26.4.1 resources...");
    task_log("Prepare", "running", "Starting horizon-prepare for 26.4.1...");
    let prep_log = |s: &str| {
        log(s);
        task_log("Prepare", "running", s);
    };
    let prep_progress = |frac: f32| {
        let pct = (frac.clamp(0.0, 1.0) * 100.0).round() as usize;
        progress(pct, 100);
    };
    horizon_prepare::prepare_with_progress(&options, &prep_log, &prep_progress)?;
    task_log("Prepare", "done", "Minecraft 26.4.1 resources ready");

    // 6. Optional sounds: failure leaves the game silent, not broken.
    let sound_log = |s: &str| {
        log(s);
        task_log("Sounds", "running", s);
    };
    if let Err(e) = horizon_prepare::sounds(home, Some(&minecraft), &sound_log) {
        log::warn!("Prepare: no sounds: {e}");
        task_log("Sounds", "done", "Skipped optional sounds");
    } else {
        task_log("Sounds", "done", "Sounds ready");
    }
    Ok(())
}

/// Checks whether `dir` contains the pinned 26.4.1 client version JSON and JAR.
fn has_version(dir: &Path) -> bool {
    let v = dir.join("versions").join(VERSION);
    v.join(format!("{VERSION}.json")).is_file() && v.join(format!("{VERSION}.jar")).is_file()
}

/// Finds the player's own Minecraft: Java Edition 26.4.1 folder in app data,
/// `/sdcard/MoltenCraft/minecraft`, or legacy `/sdcard/MargyMC/minecraft`.
fn find_minecraft(
    home: &Path,
    log: &dyn Fn(&str),
    progress: &dyn Fn(usize, usize),
    cancelled: &AtomicBool,
) -> Result<PathBuf, String> {
    let private = home.join(MINECRAFT);
    let public = PathBuf::from(PUBLIC);
    let legacy = PathBuf::from(LEGACY_PUBLIC);
    let mut asked_access = false;
    loop {
        if cancelled.load(Ordering::Relaxed) {
            return Err("Cancelled by player.".to_owned());
        }
        if has_version(&private) {
            return Ok(private);
        }
        if all_files_access() {
            if has_version(&public) {
                return Ok(public);
            }
            if has_version(&legacy) {
                log::info!("Prepare: using legacy folder {LEGACY_PUBLIC}");
                return Ok(legacy);
            }
        }
        if !all_files_access() {
            if !asked_access {
                asked_access = true;
                ask_all_files_access();
            }
            progress(0, 0);
            log(&format!(
                "Allow MoltenCraft to access all files to read your Minecraft {VERSION} from\n{PUBLIC}\n\n\
                 (Existing {LEGACY_PUBLIC} installs are also detected.)\n\n\
                 Waiting for the permission..."
            ));
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if std::fs::create_dir_all(&public).is_ok() {
            let _ = std::fs::write(
                public.join("README.txt"),
                "Put your own Minecraft: Java Edition 26.4.1 here, from a computer or a launcher \
                 that has played it:\n\n  versions/26.4.1/26.4.1.json and 26.4.1.jar\n  libraries/\n  \
                 assets/ (indexes and objects)\n  server.jar (the 26.4.1 server)\n\n\
                 MoltenCraft prepares its resources from them once.\n",
            );
        }
        progress(0, 0);
        log(&format!(
            "Copy your own Minecraft: Java Edition {VERSION} to\n{PUBLIC}\n\n\
             versions/{VERSION}, libraries and assets from a Minecraft folder that has played {VERSION}, \
             and the {VERSION} server jar as server.jar.\n\n\
             (Existing {LEGACY_PUBLIC} installs are also supported.)\n\nWaiting for it..."
        ));
        std::thread::sleep(Duration::from_secs(3));
    }
}
