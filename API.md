# NOTE App SDK 0.5.1 API 参考

[English reference](API.en.md) · [快速入门](README.md)

C/C++ 的声明在 `tools/note_app_sdk/cpp/note_app.h`、`note_app_services.h` 和 `tools/note_app_sdk/note_app_abi.h`。Rust 签名在 `tools/note_app_sdk/rust/src/lib.rs`、`services.rs`、`icons.rs` 和 `heap.rs`，新建工程后也可在其 `sdk/` 内查到。两种绑定使用同一组 `note-app-4` 事件、像素和服务。

## 回调、输入与系统栏

实现 C/C++ 的 `note_app_on_event(NoteAppCall*)`，或在 Rust 模板中用 `Session` 实现应用的事件处理。宿主串行执行回调。回调交换区、回包内容和恢复数据都只在本次回调内借用。需要跨回调使用的数据应复制到应用自己的内存。返回 `NOTE_APP_OK` 或 `Ok(())` 提交本次输出。

| 事件 | 处理内容 |
| --- | --- |
| `START` | 初始化实例、读取可选恢复数据。需完整触摸时调用 `note_app_use_pointer_events` 或 `Session::use_pointer_events`。 |
| `REDRAW` | 读取内容区原点、宽高、屏幕方向和布局代次。布局更改后重绘完整内容区。 |
| `TOUCH` | 以内容区左上角为原点。完整触摸依次送出 Down、Move、Up 或 Cancel，Move 可合并。Cancel 或布局更改后清除本次触摸状态。默认可处理 Tap 等离散手势。 |
| `KEY` | 上、下、中键的短按动作和系统 Back。侧边内滑由系统判定，应用可在收到 Back 后关闭自己的子页。底边上滑由系统打开快捷栏。 |
| `TIMER` | 执行一次定时动作。C/C++ 用 `note_app_timer_set` 或 `note_app_timer_cancel`，Rust 用 `set_timer` 或 `cancel_timer`。延迟 1–2,147,483,647 ms，重新设置会替换此前的定时器。 |
| `SERVICE_RESULT` | 按请求编号核对结果，检查服务状态，再读取字段或字节。 |
| `FRAME_RESULT` | 回收与帧号关联的应用状态，根据显示终态决定是否重画。 |
| `SUSPEND`、`CLOSE` | 挂起时可保存短状态，正常关闭时释放框架缓存和实例分配。宿主撤销前台定时器及 I/O。 |

`note_app_set_chrome` 和 `Session::set_chrome` 可请求全屏、仅状态栏或状态栏加标题，初始化为状态栏加标题。应用以新布局的 `REDRAW` 为准。所有模式的全局边缘手势都由 Shell 处理，从快捷栏选「应用」可退出。应用设计应适应 NOTE 的 480 × 800 竖屏和 800 × 480 横屏。

- 在 `NOTE_APP_KEY_BACK` 或 `KEY_BACK` 回调中完成 App 内返回后，调用 `note_app_handle_back` 或 `Session::handle_back`。根页直接返回成功，Shell 会显示退出确认。异步重绘和返回回执相互独立。
- App 自行绘制菜单、设置页或返回按钮，内容区右上角与其他位置同样可以接收 App 输入。
- App 的退出操作调用 `note_app_request_exit(call)` 或 `Session::request_exit()`。回调成功返回后，宿主关闭该实例并直接回到应用总览。接口在系统 Back、挂起及关闭回调中返回无效。系统 Back 用既有的处理回执，根页未处理时由系统确认。

将大任务拆到有结果回调的服务和短工作步。设备在单次原生回调超过 3 秒时重启，冷启动回到系统。浏览器 Worker 的启动等待为 2.5 秒，其余回调为 0.5 秒。实体 NOTE 在可信原生模式下运行，原生应用与系统共享地址空间。仅安装信任的来源。

## 像素与实例内存

- C/C++ 使用 `note_app_frame_begin`、`note_app_frame_write`、`note_app_frame_commit` 和 `note_app_frame_cancel`。Rust 使用 `Session::frame_begin`、`frame_write`、`frame_commit`、`frame_cancel`。
- 每个实例的帧号从 1 开始递增。一个帧可跨多个回调，每个回调用同一帧号。各布局的首帧覆盖完整内容区，后续帧可写任意合法矩形。旋转或系统栏变化时丢弃旧布局的候选帧。
- 黑白为 1 bpp，0 黑、1 白。四灰为 2 bpp，0 黑、3 白。源块每一行从最高位开始，步长以字节计，至少为行像素数乘位深后除以 8 向上取整。源块的首像素对应矩形左边，可位于屏幕上的任意像素。每回调可复制最多 32 个块，共 96 KiB；复制后源缓冲可立即复用。
- `commit` 提交候选帧。已接受的帧按帧号报告 `DISPLAYED`、`SUPERSEDED`、`CLOSED` 或 `FAILED`，其中 `DISPLAYED` 由宿主的面板管线回执触发。不能把 SDK 复制成功用作已显示的依据。被取消的候选更新不会显示。
- C/C++ 的 `note_app_alloc` 失败返回空指针。Rust 的 `Session::allocate` 返回 `Result<NonNull<u8>>`，空间不足时返回 `Error::NoMemory`。分配需为非零字节，对齐是至多 4096 的 2 的幂。可在同一实例的后续回调释放，Rust 释放时使用原 `Layout`。空间不足时可释放当前缓存或改用较小的块。

## 系统资源、包资源与前台服务

调用成功表示请求已加入回调输出。完成后收到 `SERVICE_RESULT`，可以继续提交后续请求。每次回调最多提交 4 个请求，共用 4096 字节输出区。单个回包数据最多 2048 字节。C/C++ 的 `note_app_reply` 返回借用结果，Rust 可用 `Session::copy_service_reply` 把结果复制到调用方缓冲。离开前台、更新或拔卡后需重新取得当前实例的句柄与游标。

| 能力 | C/C++ | Rust `Session` |
| --- | --- | --- |
| 字体与图标 | `note_app_resource_list`、`note_app_font_glyphs`、`note_app_icon_glyphs` | `resource_list`、`font_glyphs`、`icon_glyphs` |
| 包内资源 | `note_app_asset_list`、`note_app_asset_stat`、`note_app_asset_read` | `asset_list`、`asset_stat`、`asset_read` |
| SD 与专属数据 | `note_app_file` 使用 `NOTE_APP_FILE_*` 操作 | `file_list`、`file_stat`、`file_read`、`file_write`、`file_truncate`、`file_mkdir`、`file_rename`、`file_remove` |
| HTTP(S) | `note_app_http_open`、`note_app_http_read`、`note_app_http_close`、`note_app_cancel_request` | `http_open`、`http_read`、`http_close`、`cancel_request` |
| PCM 音频 | `note_app_audio_start`、`note_app_audio_read`、`note_app_audio_write`、`note_app_audio_stop` | `audio_start`、`audio_read` 或 `audio_read_blocks`、`audio_write` 或 `audio_write_pcm`、`audio_stop` |
| 时钟、加速度和灯 | `note_app_clock_read`、`note_app_motion_read`、`note_app_led_set` | `clock_read`、`motion_read`、`led_set` |
| 只读待办与备忘 | `note_app_todo_list`、`note_app_memo_list`、`note_app_memo_read` | `todo_list`、`memo_list`、`memo_read` |
| 锁屏与提醒 | `note_app_lock_publish`、`note_app_lock_remove`、`note_app_notify_schedule`、`note_app_notify_cancel` | `lock_publish`、`lock_remove`、`notify_schedule`、`notify_cancel` |
| 短恢复点 | `note_app_save_state`、`note_app_restore_state` | `save_state`、`restore_state` |

- **字体。** 系统提供 16、20、24、32、40 像素，支持常规和粗体。枚举接口给出图标可用尺寸，图标使用固定的 `NOTE_APP_ICON_*` 或 `note_app_sdk::icons` ID。一次请求最多 16 个 Unicode 字符或图标 ID。根据结果实际消耗的个数续传。字形记录包含行高、基线、偏移和以 1/16 像素计的前进距离。纵偏移以基线向上为正。掩码每行从高位开始，1 表示墨色。实际 ID 与请求 ID 不同时表示缺字替换，实际 ID 为 0 表示没有可用的字形。
- **包资源。** 路径相对于 `assets/`。可以查询长度及 SHA-256，以任意字节偏移每次读最多 2048 字节。宿主校验实际读取的内容。应用专属目录在 `/app/data/<ID>/`，使用相对路径和 `NOTE_APP_FILE_OWN_DATA` 或 `FileScope::OwnData`。SD 文件每次至多读写 2048 字节，其他卡内文件用从卡根目录计算的相对路径。
- **网络与设备。** HTTP 请求返回状态码及流句柄，同一前台实例可使用一个 HTTP 流。分块读取到 EOF 后关闭，可取消等待中的请求。真机将重定向作为 3xx 回包交给应用。PCM 为 16 kHz、16 位小端单声道，每块至多 256 样本，一次最多读取 4 块，末块可同时带 EOF。时钟返回单调毫秒、UTC 有效标志、秒数和时区偏移。运动值以 mg 计。
- **锁屏与睡眠。** 应用按非零来源及条目 ID 登记带 UTC 起止时间的内容，并按非零预约 ID 登记 UTC 到期通知。系统从用户选择的来源取当前候选内容并执行唤醒。应用在 `SUSPEND` 写入最多 192 字节，并在下次 `START` 读取同卡会话的恢复点。普通重启回到系统，更新、卸载和拔卡可使相关记录失效。长久保存的数据写入应用专属目录。
- **错误处理。** 同步返回的 Invalid、Inactive、Full、InvalidText、NoMemory 表示参数、会话、缓冲或内存问题。异步服务分别报告 Busy、Limit、NoMemory、Offline、Timeout、Stale、Cancelled、IO、Exhausted、Uncertain 等。遇到 Stale 时重新获取句柄或游标。遇到 IO 或 Uncertain 时先查验目标文件和当前卡会话，再决定是否重试写入。浏览器模拟器使用虚拟 SD、传感器、音频和网络测试数据。

## 构建与包限制

| 资源 | 限制 |
| --- | --- |
| `.zxa` | 整包 4 MiB、单条目 1 MiB、共 32 条目，包含清单、两个载荷、可选图标和资源。 |
| `heap_bytes` | 实例堆 0–512 KiB，默认 256 KiB，生成的示例可设较小的预算。实际可分配容量也取决于可用连续内存。 |
| `wasm_stack_bytes` | 16–128 KiB，按 16 字节对齐，默认 32 KiB。 |
| `wasm_memory_bytes` | 固定 Wasm 线性内存，按 64 KiB 对齐，最多 32 页，即 2 MiB。至少容纳所选堆、栈、105,816 字节回调交换区及实际模块其他静态数据。函数表最多 1024 项。 |

构建与打包器会提示超限的字段或载荷。修改预算后重建两个载荷再打包。SDK 为 Xtensa ELF 执行布局检查，利用乐鑫 ELF Loader 官方构建脚本生成包内的原生载荷。开发者应通过本 SDK 构建，不应手工改写已打包的载荷。
