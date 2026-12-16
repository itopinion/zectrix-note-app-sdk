# ZECTRIX NOTE App SDK 0.5.1

[English quickstart](README.en.md) · [API 参考](API.md)

## 下载 SDK 0.5.1

[Rust ZIP](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/zectrix-note-app-sdk-rust-0.5.1.zip) · [C/C++ ZIP](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/zectrix-note-app-sdk-c-cpp-0.5.1.zip) · [SHA256SUMS](https://github.com/itopinion/zectrix-note-app-sdk/releases/download/v0.5.1/SHA256SUMS)

按开发语言下载一个 ZIP 即可。也可以直接克隆本仓库，获取两种语言的源码和全部模板。仅适用于 **ZECTRIX NOTE**，NOTE4 和 NOTE4C 不支持本 SDK。

C/C++ 与 Rust 各有独立压缩包。任选一种，构建 ESP32-S3 ELF 和浏览器 Wasm，打成一份 `.zxa`，原样装到 NOTE 和浏览器模拟器。两端都要求宿主框架 8 或以上，使用 `note-app-4` 和 `.zxa` v1。应用可以用自己的 UI 框架，只需按 API 提交内容区像素并处理输入。

## 界面风格由 App 决定

开发者自行决定页面布局、菜单位置、控件、字体和字号，也可以自行选择 LVGL 版本、其他 UI 框架或直接绘制像素。系统字体和图标按需调用，也可以随包提供自己的资源。每个页面可以选全屏、仅状态栏或状态栏加标题。

想贴近 NOTE 自带应用的风格，可以参考 Rust 的「设备工具」模板。它在 App 内实现直角菜单和无框设置页返回。C/C++ 的 LVGL 样例也展示了没有菜单的内容页。两种样例的布局和样式均可自由修改。

## 准备工具

在 Linux 或 Windows 的 WSL 中操作。下载 ZIP 后，对照发行页的 `SHA256SUMS` 校验所选压缩包。解压或克隆后，在 SDK 根目录执行 `sha256sum -c SHA256SUMS`，再按所选语言运行下方命令。

| 需要 | 工具 |
| --- | --- |
| 两种 SDK | 激活 ESP-IDF 5.5.6，自带 Python 环境、pyelftools 和 Xtensa GNU 工具链；准备 Node.js 20 以上。解压包已包含乐鑫 ELF Loader 2.1.0 的构建脚本。 |
| C/C++ | 激活 Emscripten SDK 4.0.15。首次使用时执行 `embuilder build libc libdlmalloc`。使用 LVGL 模板时另备 LVGL 9.6.0 源码。 |
| Rust | 安装 ESP Rust 1.94.0.2，准备同版本的宿主标准库及 `rust-src`。Rust 模板的 Wasm 分配器依赖 Cargo 下载的 `dlmalloc` 0.2.11。 |
| 自定义图标 | 在运行 SDK 的 Python 环境安装 Pillow。 |

工具版本和校验值见 [sdk-lock.json](tools/note_app_sdk/sdk-lock.json)。仓库和发行包均包含 ELF Loader 构建脚本。若需指定其他组件目录，请使用 `--loader-dir`。

## 新建并构建

打包时可以用 `pack --orientation portrait` 声明仅支持竖屏，或用 `--orientation landscape` 声明仅支持横屏。省略这个参数或传入 `--orientation both` 表示支持横竖屏。C/C++ 和 Rust 使用同一参数。

### C/C++ · 随 App 编译 LVGL

```bash
sdk=tools/note_app_sdk/sdk.py
app_dir="$PWD/../my-lvgl"
python3 "$sdk" doctor --language cpp
python3 "$sdk" new "$app_dir" --language cpp
python3 "$sdk" build "$app_dir" --dependency lvgl=/path/to/lvgl
python3 "$sdk" pack "$app_dir" --id dev.example.lvgl --name "LVGL 绘图" --gray-levels 4
python3 "$sdk" verify "$app_dir/build/note_app.zxa"
```

用 `--language c` 生成 C11 工程，或用 `cpp` 生成 C++17 工程。将 `/path/to/lvgl` 替换为包含 `src/` 的 LVGL 源码目录，也可放到工程的 `vendor/lvgl` 并省略 `--dependency`。在 `src/demo.c` 或 `src/demo.cc` 编辑绘制与输入逻辑。

`note-app.json` 的 `source_dirs` 递归收集 `.c`、`.cc`、`.cpp`、`.cxx` 和 `.S`。用 `include_dirs` 添加头文件目录，`defines` 声明宏，`dependencies` 声明依赖源码根目录。以 `@名称/` 开头的路径从该依赖的根目录解析。使用其他 UI 框架时可以修改这些字段和应用源码。依赖选用 freestanding 构建配置，C++ 关闭异常和 RTTI。用 `note_app_alloc` 和 `note_app_free` 管理应用内存。

### Rust · 直接提交像素

```bash
sdk=tools/note_app_sdk/sdk.py
app_dir="$PWD/../my-pixels"
python3 "$sdk" doctor --language rust
python3 "$sdk" new "$app_dir" --language rust --template pixels
python3 "$sdk" build "$app_dir"
python3 "$sdk" pack "$app_dir" --id dev.example.pixels --name "Rust 像素"
python3 "$sdk" verify "$app_dir/build/note_app.zxa"
```

在 `src/lib.rs` 修改示例，通过 `Session` 处理输入、提交帧和调用服务。可在 `Cargo.toml` 声明与 `no_std` 目标兼容的依赖，修改后同步更新 `Cargo.lock`。未在 rustup 注册 `esp` 时，给 `doctor` 和 `build` 都传入 `--rust-dir /path/to/esp-rust`。Cargo 已缓存依赖后，可加 `build --offline`。

| Rust 模板 | 可验证的功能 |
| --- | --- |
| `pixels` | 黑白与四灰、自绘页面、非整字节对齐的局部刷新、完整触摸。 |
| `course` | `assets/courses.tsv` 的前两行属于今天，后两行属于明天。每行是 `HH:MM|HH:MM|课程|教室`。示例读取设备时钟、绘制课程，登记下一节课和提醒，并在挂起后接续所看日期。 |
| `sync` | HTTP 分块、取消、SD 缓存、读取待办与备忘。真机联网时，将 `strings.txt` 中的地址换成 NOTE 可访问的测试服务。 |
| `device` | 加速度、自绘菜单与偏好页、主动退出、应用内返回、指示灯、16 kHz 单声道 PCM 录放。 |

## 图标、资源与更新

- 工程根目录的静态 `icon.png` 会在 `pack` 时自动居中转换为 48 × 48 黑白图标。PNG 的两边各不超过 1024 像素，文件不超过 4 MiB，透明背景合成为白色。
- 将普通资源文件放在工程的 `assets/`。文件名和目录名可使用 ASCII 字母、数字、下划线、连字符及内部句点。路径从 `assets/` 下计算，最多 121 字节。系统保留 `icon.1bpp`。
- 更新已安装应用时沿用 `--id`，提高 `--version-code`。用 `--output` 指定新的 `.zxa` 文件名。打包工具会保留原输出文件。可用 `--version` 设置面向用户的版本号。

## 安装同一份包

1. 记录 `verify` 输出的整包 SHA-256。浏览器模拟器通过「应用包」选择 `.zxa`，在模拟文件管理里打开 `app` 文件夹并点「安装应用」。
2. 将同一文件复制到实体 SD 的 `/app/`。在 NOTE 的文件管理器打开包，选择「安装应用」。两端安装后都从「应用」总览启动，若首屏只有内置应用则翻到下一页。
3. 运行示例后点按色块，确认只改变该色块。色块左上角在内容区 `(23, 107)`。改变横竖屏后再点一次。从屏幕底边上滑，在快捷栏点「应用」退出。侧边内滑先让 App 返回子页，根页由系统提示确认退出。「设备工具」样例另有自绘菜单，可在其中直接退出。
4. 保留原 `.zxa`、整包 SHA-256、`build/note_app.app.elf.debug` 和故障对应的串口日志。诊断原生错误时，可用随包的 `tools/note_app_sdk/third_party/elf_loader/tool/elf_addr2line.py --help` 查询如何通过程序计数器和运行时地址定位源码。

只想检查一个编译目标时，可以用 `build --target elf` 或 `build --target wasm`。正式打包需要基于同一项目与预算构建的两个载荷。像素、系统手势及字形接口见 [API 参考](API.md)。
