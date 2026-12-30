# MoltenCraft

**MoltenCraft** is an Android fork of **MargyMC** (an Android port of the Rust-based **Horizon** Minecraft Java `26.4.1` engine powered by Vulkan) featuring a unified Bedrock **Ore UI** interface, touch-friendly controls, stability fixes, and quality-of-life improvements.

> **Disclaimer:** MoltenCraft is an independent, unofficial open-source project. It is **not** affiliated with, endorsed by, or associated with Mojang AB or Microsoft. No copyrighted Minecraft game files or assets are bundled in this repository or APK.

---

## Features

- **Native Rust Engine on Android** — Runs Minecraft Java `26.4.1` natively via Rust + Vulkan (`arm64-v8a`), without a JVM launcher overhead.
- **Unified Ore UI Interface** — Replaces bare native menus with a cohesive charcoal/stone Ore UI theme (`0px` corners, crisp borders, dynamic Android 12+ **Monet** accent color & custom Hue slider).
- **Mobile Inventory & Container Controls** — Dedicated `Quick Move`, `Drop`, and `Drop 1` action bar, touch-friendly slot highlights, long-press split-stack bar, and symmetric safe-area-aware layouts.
- **Integrated Touch Controls** — Classic D-Pad or joystick mode, swappable Jump/Sneak buttons, sprint button, pinch gesture toggle, and an in-game layout editor.
- **Consistent Input Dialogs** — Unified square `X` clear/dismiss buttons across inventory search, recipe book search, options/language/catalog search, resource pack search, world select search, and the nickname editor.
- **Background Resource Pack Reloads** — Resource pack extraction, atlas rebuilds, and mip chain generation run off the main UI/render thread to prevent Android ANRs.
- **Add-on Management** — Built-in Mods, Shaders, and Resource Packs UI with Android document picker import, online Horizon catalog browsing, and one-tap deletion.
- **Adaptive & Monochrome App Icon** — Full launcher mipmap suite (`mdpi`–`xxxhdpi`), adaptive icon foreground/background, and Android 13+ Monet themed monochrome icon layer.
- **Parallel Setup Loader** — Multi-lane setup progress card with live task log switching and toggleable fast load mode.

---

## Compatible Asset Formats

MoltenCraft uses Horizon's asset formats (not Fabric/Forge `.jar` mods or Iris/OptiFine shaderpacks):

| Type | Format | Folder |
| --- | --- | --- |
| Mods | `.hmod` (content / WebAssembly) | `horizon-mods/` |
| Shaders | `.hshader` | `shaderpacks/` |
| Resource Packs | Java `26.4.1` `.zip` | `resourcepacks/` |
| Datapacks | Standard Java datapacks (partial) | `saves/<world>/datapacks/` |

Game files and assets are read from `/sdcard/MoltenCraft/` (with legacy fallback to `/sdcard/MargyMC/`).

---

## Screenshots

<!-- Replace placeholders with device captures -->
| Title / Worlds | Inventory (Ore UI) | Settings / Add-ons |
| :---: | :---: | :---: |
| _Coming soon_ | _Coming soon_ | _Coming soon_ |

---

## Building from Source

### Prerequisites

- **Rust** (stable toolchain) with target `aarch64-linux-android`
- **JDK 17** (e.g. Corretto 17)
- **Android SDK** (`platforms;android-35`, `build-tools;36.1.0`)
- **Android NDK** (`28.1.13356709`)

### Build APK (arm64-v8a)

```bash
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.1.13356709"
export ANDROID_NDK_ROOT="$ANDROID_NDK_HOME"
export BUILD_TOOLS="$ANDROID_HOME/build-tools/36.1.0"
export PROFILE=fast # or "release"

bash android/build-apk.sh
```

The built APK will be written to `android/out/horizon.apk`.

### CI / GitHub Actions

Every push to `main` touching `android/**`, `crates/**`, `Cargo.toml`, `Cargo.lock`, or `.github/workflows/android-build.yml` automatically builds and uploads the `MoltenCraft-arm64-v8a` artifact.

---

## Credits

- **[Horizon](https://github.com/horizon-rust/horizon)** — Upstream Rust Minecraft Java engine and protocol implementation.
- **MargyMC** — Android port base for Horizon on `arm64-v8a` Vulkan.
- **AltSquad** — MoltenCraft fork, Ore UI redesign, mobile controls, and Android fixes.

---

## License

This project follows the licensing terms in [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
