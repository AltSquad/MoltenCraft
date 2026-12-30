//! MoltenCraft (Horizon) on Android: preparing the resources on the phone, from the player's
//! own copy of Minecraft 26.3, when the game folder has none (the first start). It runs before the
//! game's event loop, in a mode of its own: a thread prepares while this one keeps the activity
//! answering, an Ore UI overlay shows the steps and progress, and the app starts again once it is
//! done.
//!
//! The APK carries what it takes and nothing of Mojang's: Zalith Launcher 2's OpenJDK 25 for
//! Android (`assets/jre/*.tar.xz`, GPLv2 with the Classpath Exception), MoltenCraft's exporters
//! (`assets/prepare.zip`: research-lock.json, their sources and their classes), and `java` and
//! `javac` as programs in the library folder (`libhorizonjava.so`, `libhorizonjavac.so`).
use std::ffi::CString;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use winit::platform::android::activity::{AndroidApp, InputStatus, MainEvent, PollEvent};

/// The resources the game reads (game.rs's default `--resources`).
const RESOURCES: &str = ".local/horizon-client/26.3";
/// The Minecraft the app downloaded, in its private folder.
const MINECRAFT: &str = "minecraft";
/// The primary Minecraft folder a player copies over: on the phone's storage, where any file
/// manager and a computer over USB reach it (the app asks for access to all files to read it).
const PUBLIC: &str = "/sdcard/MoltenCraft/minecraft";
/// Legacy storage folder kept for backwards compatibility with existing installs.
const LEGACY_PUBLIC: &str = "/sdcard/MargyMC/minecraft";
/// The pinned version.
const VERSION: &str = "26.3";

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

/// Auto-detects the optimal parallel lane count (`1..=3`) from `/proc/meminfo` and CPU cores
/// so phones with >= 6 GiB RAM run Server + Client + Assets in parallel while low-RAM phones stay OOM-safe.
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
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(2);
    if ram_mb >= 6144 && cores >= 4 {
        3
    } else if ram_mb >= 4096 && cores >= 2 {
        2
    } else {
        1
    }
}

/// The resources are prepared.
pub fn prepared(home: &Path) -> bool {
    home.join(RESOURCES).join("horizon-resources.json").is_file()
}

/// The setup mode: returns when the app should start again (prepared), cancel, or stop.
pub fn run(app: &AndroidApp, home: &Path, status: fn(&str), restart: fn()) {
    app.poll_events(Some(Duration::ZERO), |_| {});
    if let Ok(mut iter) = app.input_events_iter() {
        while iter.next(|_| InputStatus::Handled) {}
    }
    let shared = Arc::new(Mutex::new(SetupState::default()));
    let auto_lanes = detect_optimal_lanes();
    let fast_load = Arc::new(AtomicBool::new(auto_lanes > 1));
    let library = library_dir();
    let assets = app.asset_manager();
    // The archives in the APK, read here: the asset manager stays on this thread.
    let read_asset = |name: &str| -> Option<Vec<u8>> {
        let name = CString::new(name).ok()?;
        let mut asset = assets.open(&name)?;
        let mut bytes = Vec::new();
        asset.read_to_end(&mut bytes).ok()?;
        Some(bytes)
    };
    let jre = home.join("jre");
    let kit = read_asset("prepare.zip");

    let spawn_worker = |archives: Vec<Option<Vec<u8>>>, kit: Option<Vec<u8>>| {
        let shared = shared.clone();
        let fast_load = fast_load.clone();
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
            .name("Prepare".into())
            .spawn(move || {
                let log = |text: &str| {
                    log::info!("Prepare: {text}");
                    set_text(text);
                };
                let result = setup(
                    &home,
                    &jre,
                    archives,
                    kit,
                    library,
                    &log,
                    &set_progress,
                    &fast_load,
                    auto_lanes,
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
            return;
        }
        if let Some(action) = crate::take_setup_action() {
            match action {
                0 => {
                    log::info!("Prepare: cancelled by player");
                    return;
                }
                1 => {
                    let retry_done = shared.lock().map(|s| s.done).unwrap_or(None);
                    if started && retry_done == Some(false) {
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
                        if spawn_worker(retry_archives, kit.clone()).is_err() {
                            crate::show_progress("Could not restart preparing.", 0, 0, true, false);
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
                                s.record_task("Java Runtime", "running", "Unpacking Java runtime archives...");
                            }
                            let _ = status;
                            crate::show_progress_ext(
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
                        if spawn_worker(initial_archives, kit.clone()).is_err() {
                            crate::show_progress("Could not start preparing.", 0, 0, true, false);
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
                crate::show_progress_ext(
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
                crate::show_progress_ext(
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
                    crate::show_progress("Ready. Starting MoltenCraft...", 1, 1, false, false);
                    std::thread::sleep(Duration::from_millis(800));
                    restart();
                    return;
                }
                // Wait for Retry or Cancel button on the Ore UI overlay.
                Some(false) => {}
                None => {}
            }
        }
    }
}

/// The folder Android unpacked the app's libraries to (holding `libhorizonjava.so`).
fn library_dir() -> Option<PathBuf> {
    let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
    let mut fallback: Option<PathBuf> = None;
    for path in maps.lines().filter_map(|line| line.split_whitespace().nth(5)) {
        if path.ends_with("/libmolten_loader.so") || path.ends_with("/libhorizon.so") {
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

#[allow(clippy::too_many_arguments)]
fn setup(
    home: &Path,
    jre: &Path,
    archives: Vec<Option<Vec<u8>>>,
    kit: Option<Vec<u8>>,
    library: Option<PathBuf>,
    log: &(dyn Fn(&str) + Sync),
    progress: &dyn Fn(usize, usize),
    fast_load: &AtomicBool,
    auto_lanes: usize,
    task_log: &(dyn Fn(&str, &str, &str) + Sync),
) -> Result<(), String> {
    let library = library.ok_or("The app's library folder was not found.")?;
    // Java, once: decompress XZ archives in parallel when Fast Load is enabled.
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
                            let mut tar = Vec::new();
                            lzma_rs::xz_decompress(&mut bytes.as_slice(), &mut tar)
                                .map_err(|e| format!("Java runtime: {e}"))?;
                            Ok::<_, String>(tar)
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
            for bytes in &raw_archives {
                let mut tar = Vec::new();
                lzma_rs::xz_decompress(&mut bytes.as_slice(), &mut tar)
                    .map_err(|e| format!("Java runtime: {e}"))?;
                out.push(tar);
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
    // Exporters (sources, classes, research-lock.json): every start, they are small.
    log("Unpacking MoltenCraft's exporters...");
    task_log("Setup", "running", "Unpacking exporter sources...");
    let kit = kit.ok_or("This build has no exporters.")?;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(kit)).map_err(|e| e.to_string())?;
    zip.extract(home).map_err(|e| e.to_string())?;
    let log_seq = |s: &str| {
        log(s);
        task_log("Setup", "running", s);
    };
    let minecraft = find_minecraft(home, &log_seq, progress)?;
    task_log("Setup", "done", "Minecraft 26.3 files verified");
    progress(0, 0);
    let server_jar = Some(minecraft.join("server.jar")).filter(|p| p.is_file());
    let cache = home.join("tmp");
    let _ = std::fs::create_dir_all(&cache);
    let path = |name: &str| library.join(name).to_string_lossy().into_owned();
    // The environment of the preparer's Java processes. The folder with libjvm.so goes first:
    // the launcher re-executes itself when LD_LIBRARY_PATH holds a libjvm.so anywhere else,
    // and on Android it re-executes $JAVA_HOME/bin/java, which the data folder may not run.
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
    crate::set_env(&env);
    let options = horizon_prepare::Options {
        root: home.to_path_buf(),
        import: true,
        minecraft_dir: Some(minecraft.clone()),
        server_jar,
        java_home: Some(jre.to_path_buf()),
    };
    log("Preparing the resources from your Minecraft...");
    let parallel = horizon_prepare::Parallel {
        max_lanes: auto_lanes,
        enabled: fast_load,
        task_log,
    };
    horizon_prepare::prepare_parallel(&options, log, parallel)?;
    // The sounds are optional: a failure leaves the game silent, not broken.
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

/// A folder with the pinned version's client: the version file and the jar.
fn has_version(dir: &Path) -> bool {
    let v = dir.join("versions").join(VERSION);
    v.join(format!("{VERSION}.json")).is_file() && v.join(format!("{VERSION}.jar")).is_file()
}

/// The player's own Minecraft 26.3: one downloaded before, else the public folder (or legacy
/// `/sdcard/MargyMC/minecraft`), else, with a Microsoft app in this build, the player's choice
/// of a download (signed in with the account that owns the game) or the folder.
fn find_minecraft(
    home: &Path,
    log: &dyn Fn(&str),
    progress: &dyn Fn(usize, usize),
) -> Result<PathBuf, String> {
    let downloaded = home.join(MINECRAFT);
    let public = PathBuf::from(PUBLIC);
    let legacy = PathBuf::from(LEGACY_PUBLIC);
    let mut folder = horizon_client::msa::client_id().is_none();
    let mut asked_access = false;
    loop {
        if has_version(&downloaded) {
            return Ok(downloaded);
        }
        if crate::all_files_access() {
            if has_version(&public) {
                return Ok(public);
            }
            if has_version(&legacy) {
                log::info!("Prepare: using legacy folder {LEGACY_PUBLIC}");
                return Ok(legacy);
            }
        }
        if !folder {
            // Download or folder.
            match crate::choose(
                "MoltenCraft needs your own Minecraft: Java Edition 26.3.\n\n\
                 Download it from Mojang, signing in with the Microsoft account that owns it, \
                 or copy your Minecraft folder to the phone yourself?",
                "Download",
                "Use a folder",
            ) {
                0 => match download(home, &downloaded, log, progress) {
                    Ok(()) => {
                        progress(0, 0);
                        continue;
                    }
                    Err(e) => {
                        progress(0, 0);
                        log(&format!("Downloading failed:\n{e}"));
                        std::thread::sleep(Duration::from_secs(4));
                        continue;
                    }
                },
                _ => folder = true,
            }
        }
        if !crate::all_files_access() {
            if !asked_access {
                asked_access = true;
                crate::ask_all_files_access();
            }
            progress(0, 0);
            log(&format!(
                "Allow MoltenCraft to access all files, to read your Minecraft from\n{PUBLIC}\n\n\
                 (Existing {LEGACY_PUBLIC} installs are also detected.)\n\n\
                 Waiting for the permission..."
            ));
            std::thread::sleep(Duration::from_secs(2));
            continue;
        }
        if std::fs::create_dir_all(&public).is_ok() {
            let _ = std::fs::write(
                public.join("README.txt"),
                "Put your own Minecraft: Java Edition 26.3 here, from a computer or a launcher \
                 that has played it:\n\n  versions/26.3/26.3.json and 26.3.jar\n  libraries/\n  \
                 assets/ (indexes and objects)\n  server.jar (the 26.3 server)\n\n\
                 MoltenCraft prepares its resources from them once.\n",
            );
        }
        progress(0, 0);
        log(&format!(
            "Copy your own Minecraft: Java Edition 26.3 to\n{PUBLIC}\n\n\
             versions/26.3, libraries and assets from a Minecraft folder that has played 26.3, \
             and the 26.3 server jar as server.jar.\n\n\
             (Existing {LEGACY_PUBLIC} installs are also supported.)\n\nWaiting for it..."
        ));
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// The signed-in account (signing in here when there is none), then the download.
fn download(
    home: &Path,
    dir: &Path,
    log: &dyn Fn(&str),
    progress: &dyn Fn(usize, usize),
) -> Result<(), String> {
    use horizon_client::msa;
    let client_id = msa::client_id().ok_or("This build has no Microsoft app (client ID).")?;
    if msa::load().is_none() {
        let ep = msa::Endpoints::live();
        let code = msa::device_code(&ep, &client_id)?;
        crate::copy_text(&code.user_code);
        crate::open_url(&code.verification_uri);
        progress(0, 0);
        log(&format!(
            "Sign in with the Microsoft account that owns Minecraft: Java Edition.\n\n\
             Open {}\nand enter the code (it is copied):\n\n{}\n\nWaiting for the sign-in...",
            code.verification_uri, code.user_code
        ));
        let tokens = msa::wait_for_sign_in(&ep, &client_id, &code, &|| false)?;
        log("Checking that the account owns the game...");
        // finish_sign_in refuses an account that doesn't own Minecraft: Java Edition.
        let (account, secrets) = msa::finish_sign_in(&ep, tokens)?;
        msa::save(&account, &secrets)?;
    }
    let lock: serde_json::Value = serde_json::from_slice(
        &std::fs::read(home.join("research-lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let manifest = lock["minecraft"]["manifest_sha1"]
        .as_str()
        .ok_or("research-lock.json pins no version file")?;
    crate::android_download::download_with_progress(dir, VERSION, manifest, log, progress)
}
