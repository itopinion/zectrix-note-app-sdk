# ZECTRIX NOTE App SDK 0.5.1

[中文快速入门](README.md) · [API reference](API.en.md)

## Download SDK 0.5.1

[Rust ZIP](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/zectrix-note-app-sdk-rust-0.5.1.zip) · [C/C++ ZIP](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/zectrix-note-app-sdk-c-cpp-0.5.1.zip) · [SHA256SUMS](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/SHA256SUMS)

Choose one ZIP for your language or clone this repository for both SDKs and all templates. This SDK targets **ZECTRIX NOTE** only. NOTE4 and NOTE4C are unsupported.

C/C++ and Rust ship as independent ZIPs. Either edition builds an ESP32-S3 ELF and a browser Wasm module into one `.zxa` file. Install that file unchanged on NOTE and in the browser simulator. Both hosts require framework 8 or later and use `note-app-4` and `.zxa` v1. Apps can choose their own UI toolkit and use the API to submit content pixels and receive input.

## App interface and style

Choose your own page layout, menu placement, controls, fonts, and text sizes. Use your own LVGL version, another toolkit, or draw pixels directly. The system fonts and icons are available on demand, and your app can bundle its own assets. Each page can request full screen, a status bar, or a status bar with a title.

For an optional example of the NOTE style, see the Rust device template. It draws a square-cornered menu and a borderless Back control on its settings page. The C/C++ LVGL sample shows a content page without a menu. Adapt either sample's layout and styling to your app.

## Prerequisites

For both C/C++ and Rust, pass `--orientation portrait` or `--orientation landscape` to `pack` to declare a single supported screen orientation. Omitting the option or passing `--orientation both` declares support for both.

Use Linux or WSL on Windows. For ZIP downloads, compare the archive hash with the release’s `SHA256SUMS`. After extracting or cloning, run `sha256sum -c SHA256SUMS` in the SDK root, then follow the instructions for your language.

| Edition or feature | Tools |
| --- | --- |
| Both SDKs | Activate ESP-IDF 5.5.6 with its Python environment, pyelftools, and Xtensa GNU toolchain. Use Node.js 20 or later. Each SDK includes the Espressif ELF Loader 2.1.0 build scripts. |
| C/C++ | Activate Emscripten SDK 4.0.15. On first use, run `embuilder build libc libdlmalloc`. The LVGL template also needs a copy of the LVGL 9.6.0 source. |
| Rust | Install ESP Rust 1.94.0.2 with its matching host standard library and `rust-src`. Cargo fetches `dlmalloc` 0.2.11 for the template's Wasm allocator. |
| Custom icons | Install Pillow in the Python environment that runs the SDK. |

See [sdk-lock.json](tools/note_app_sdk/sdk-lock.json) for versions and checksums. Both this repository and the ZIPs include ELF Loader build scripts. Use `--loader-dir` to select a different component directory.

## Create and build a project

### C/C++ · Compile LVGL into the app

```bash
sdk=tools/note_app_sdk/sdk.py
app_dir="$PWD/../my-lvgl"
python3 "$sdk" doctor --language cpp
python3 "$sdk" new "$app_dir" --language cpp
python3 "$sdk" build "$app_dir" --dependency lvgl=/path/to/lvgl
python3 "$sdk" pack "$app_dir" --id dev.example.lvgl --name "LVGL drawing" --gray-levels 4
python3 "$sdk" verify "$app_dir/build/note_app.zxa"
```

Use `--language c` for C11 or `cpp` for C++17. Replace `/path/to/lvgl` with the LVGL source directory containing `src/`, or put it in the project's `vendor/lvgl` and omit `--dependency`. Edit the drawing and input logic in `src/demo.c` or `src/demo.cc`.

In `note-app.json`, `source_dirs` collects `.c`, `.cc`, `.cpp`, `.cxx`, and `.S` recursively. Set header directories with `include_dirs`, macros with `defines`, and dependency source roots with `dependencies`. Paths starting with `@name/` resolve from the named dependency's root. To use another UI toolkit, edit these fields and the app sources. Use freestanding dependencies and build C++ with exceptions and RTTI disabled. Manage app memory with `note_app_alloc` and `note_app_free`.

### Rust · Draw pixels directly

```bash
sdk=tools/note_app_sdk/sdk.py
app_dir="$PWD/../my-pixels"
python3 "$sdk" doctor --language rust
python3 "$sdk" new "$app_dir" --language rust --template pixels
python3 "$sdk" build "$app_dir"
python3 "$sdk" pack "$app_dir" --id dev.example.pixels --name "Rust pixels"
python3 "$sdk" verify "$app_dir/build/note_app.zxa"
```

Edit `src/lib.rs` and use `Session` for input, frames, and services. Add `no_std`-compatible dependencies in `Cargo.toml` and update `Cargo.lock` to match. If rustup has no `esp` toolchain registered, pass `--rust-dir /path/to/esp-rust` to both `doctor` and `build`. Once Cargo has cached the dependencies, you can build with `--offline`.

| Rust template | What it demonstrates |
| --- | --- |
| `pixels` | Monochrome and four-level gray, direct drawing, partial refresh at unaligned pixel positions, and pointer phases. |
| `course` | The first two rows of `assets/courses.tsv` are for today and the next two for tomorrow. Each row uses `HH:MM|HH:MM|course|room`. The app reads the clock, displays lessons, registers the next lesson and reminder, and restores the displayed date after suspension. |
| `sync` | HTTP streaming, cancellation, SD caching, and read-only access to tasks and memos. For NOTE hardware, update the URLs in `strings.txt` to a test service the device can reach. |
| `device` | Its own menu and acceleration-unit preferences, in-app Back, direct exit, accelerometer, status LED, and 16 kHz mono PCM recording and playback. |

## Icons, assets, and updates

- The packer automatically converts the project's `icon.png` to a centered 48 × 48 monochrome icon. Use a static PNG no larger than 1024 pixels per side and 4 MiB on disk. The converter composites transparency over white.
- Put regular asset files in the project's `assets/` directory. File and directory names can contain ASCII letters, digits, underscores, hyphens, and interior periods. A path relative to `assets/` can be up to 121 bytes. `icon.1bpp` is reserved.
- To update an installed app, keep its `--id` and increase `--version-code`. Set `--output` to a new `.zxa` filename. The packer preserves previous output files. Set the user-facing version with `--version`.

## Install the same package on both hosts

1. Record the package SHA-256 from `verify`. In the browser simulator, use the app-package picker labeled **应用包** to select the `.zxa`. In the simulated File Manager, open the `app` folder and choose **Install App** (**安装应用**).
2. Copy the same file to `/app/` on a physical SD card. Open it in NOTE File Manager and choose **Install App**. On either host, launch it from **Apps** (**应用**). Advance to the next page if the first page contains only built-ins.
3. Open the pixel demo and tap the tile at content coordinate `(23, 107)`. Only the tile should change. Repeat in both orientations. A side swipe lets the app return within its UI first. At the root the system asks for confirmation. Use the dock to return to **Apps**, or use the device sample’s own menu for direct exit.
4. Keep the original `.zxa`, package SHA-256, `build/note_app.app.elf.debug`, and the matching serial log. For native diagnostics, run the included `tools/note_app_sdk/third_party/elf_loader/tool/elf_addr2line.py --help` to see how to resolve a program counter and runtime address to a source line.

Use `build --target elf` or `build --target wasm` to check an individual target. Packaging requires both payloads built from the same project and budgets. See the [API reference](API.en.md) for pixel submission, system input, and glyphs.
