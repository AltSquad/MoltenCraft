# MoltenCraft Rebase onto Horizon Nightly `fbf1ec3` (`26.4.1`)

- **Upstream base:** `horizon-rust/horizon` @ `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` (Minecraft `26.4.1`, 93 crates)
- **Previous stable MoltenCraft `main`:** `7efa089cb050ceee8fae39257c38bbbdc6e3e965` (Minecraft `26.3`, 31 crates — CI passing)

## Already Present on This Branch
- Full upstream `fbf1ec3` 93-crate workspace and `26.4.1` engine updates (`#30864`, `#30762`, `#30669`, `#30871`, `#30742`, `#30954`, `#30451`, `#30690`, `#31043`, `#31068`, `#31010`, `#22313`, `#25407`).
- `android/` launcher suite (`HorizonActivity.java`, `OreUiOverlay.java` with `askName` close button, `OreUiStyle.java`, `AndroidManifest.xml`, `build-apk.sh`, `env.sh`, `java-launcher/`).
- New Relotus app icon suite (legacy `mdpi`–`xxxhdpi` mipmaps, adaptive foreground, Android 13+ Monet monochrome layer, `ic_launcher.xml`).
- `crates/horizon-client/assets/moltencraft_logo.png`.
- MoltenCraft `README.md` and `.github/workflows/android-build.yml`.

## Remaining Rust Porting Work (31 crates -> 93 crates)

1. **Android Runtime & JNI Bridge**
   - Reconcile `android.rs`, `android_setup.rs`, `android_download.rs`, and `crates/horizon-android/` against upstream `crates/horizon-client-render/src/android_runtime.rs` and `android_gamepad.rs` (plus `winit` NativeActivity changes).
2. **Ore UI Core & Screens**
   - Port `ore_ui.rs` (including the centered square `X` `draw_search_clear` / `search_clear_rect` primitive) and `item_tooltip.rs` / `widgets.rs` / `recipe_book_screen.rs`.
   - Port `options_ui.rs` & `pack_screen.rs` into **`crates/horizon-client-render/src/options_ui.rs`** and **`crates/horizon-client-render/src/pack_screen.rs`** (moved out of `horizon-client`).
   - Port `online_catalog.rs` and `mod_converter.rs` (check `horizon-mod-*` and `horizon-pack-browser` splits to avoid duplicate code).
3. **Inventory & Title UI**
   - Port Survival/Creative Ore UI chrome, `Quick Move`/`Drop`/`Drop 1` widened buttons, and aligned inset wells into `crates/horizon-client/src/creative.rs`, `crates/horizon-client/src/container_screen.rs`, and `game.rs`.
   - Port inline `X` clear/dismiss button for World Select search into `crates/horizon-client/src/title.rs`.
4. **Touch Controls & `#30451` / `#30690` Reconciliation**
   - Port MoltenCraft's custom D-pad/sprint/layout editor from `touch.rs` onto upstream `crates/horizon-client/src/game/interface/android_touch.rs`.
   - Reconcile upstream's virtual mouse menu input (`crates/horizon-client/src/game/interface/android_menu.rs`, `#30451` + `#30690`) with MoltenCraft's custom Ore UI header close (`X`) and bottom `Quick Move`/`Drop`/`Drop 1` hitboxes so taps do not double-fire or collide.
5. **Async Local Resource Pack Reload**
   - Port `start_local_pack_reload()` from `main`'s `game/packs.rs` + `game/server_packs.rs` into upstream **`crates/horizon-client/src/game/world/server_packs.rs`** and **`crates/horizon-client-render/src/packs.rs`**.
6. **Minecraft `26.3` -> `26.4.1` Breaking Changes**
   - Update Android asset/manifest validation (`android_setup.rs` / `horizon-prepare`) for `26.4.1`:
     - `version`: `"26.3"` -> `"26.4.1"`
     - `manifest_sha1`: `11f1aefe...` -> `2e78ccd27d8b41f8450ba452a9d47689ee544578`
     - `client_sha1`: `e877b6a0...` -> `c51ee711a01fe08367403248f57ab6be85b372ac`
     - `server_sha1`: `33680f5f...` -> `20079a472e74225dc17f924ae69eb7710b372f58`
     - `accepted_asset_index_sha1`: updated to `0ce67b61...`, `da4a23ff...`
   - Update `README.md` asset format version strings once `26.4.1` APK builds green.
7. **CI Workflow**
   - Align `.github/workflows/android-build.yml` with upstream `tools/ci/rust-version` and `.github/workflows/android-arm64.yml` (`cargo check --locked --target aarch64-linux-android --no-default-features`).
