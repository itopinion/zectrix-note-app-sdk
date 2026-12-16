# NOTE App SDK 0.5.1 API reference

[中文接口参考](API.md) · [Quickstart](README.en.md)

The C/C++ declarations are in `tools/note_app_sdk/cpp/note_app.h`, `note_app_services.h`, and `tools/note_app_sdk/note_app_abi.h`. The Rust signatures are in `tools/note_app_sdk/rust/src/lib.rs`, `services.rs`, `icons.rs`, and `heap.rs`, and in the generated project's `sdk/` directory. Both bindings use the same `note-app-4` events, pixel formats, and services.

## Callbacks, input, and system bars

Implement `note_app_on_event(NoteAppCall*)` in C/C++, or use `Session` in the Rust template's event handler. The host invokes callbacks serially. The callback exchange, reply data, and restore bytes are borrowed for the current callback. Copy anything you need later into app-owned memory. Return `NOTE_APP_OK` or `Ok(())` to submit the callback's outputs.

| Event | What to handle |
| --- | --- |
| `START` | Initialize the instance and read optional restore data. Call `note_app_use_pointer_events` or `Session::use_pointer_events` to opt in to pointer phases. |
| `REDRAW` | Read the content origin, dimensions, screen orientation, and layout generation. Redraw the entire content area for a new layout. |
| `TOUCH` | Coordinates start at the top-left of the content area. Pointer phases include Down, Move, Up, and Cancel. The host may coalesce moves. Clear active touch state on Cancel or a layout change. Apps can handle discrete gestures such as Tap by default. |
| `KEY` | Receive short presses of Up, Down, and Confirm and the system Back event. The system interprets inward side swipes. On Back, the app can close its own subpage. A swipe up from the bottom opens the system shortcut bar. |
| `TIMER` | Run a one-shot action. Use `note_app_timer_set` and `note_app_timer_cancel` in C/C++, or `set_timer` and `cancel_timer` in Rust. A delay is 1–2,147,483,647 ms. Setting a timer replaces the previous timer. |
| `SERVICE_RESULT` | Match the request ID, check the service status, and read the result fields or bytes. |
| `FRAME_RESULT` | Release app state associated with the frame ID and decide whether to redraw based on the terminal status. |
| `SUSPEND`, `CLOSE` | Save short state on suspend, and release toolkit caches and instance allocations on orderly close. The host cancels foreground timers and I/O. |

Use `note_app_set_chrome` or `Session::set_chrome` to request fullscreen, status bar only, or status bar with the app title. The latter is the initial mode. Use the new bounds in the next `REDRAW`. The system Shell handles edge gestures in every mode. Users can choose **Apps** in the shortcut bar to exit. Plan layouts for NOTE's 480 × 800 portrait and 800 × 480 landscape screens.

Use asynchronous services and short callbacks. On NOTE, a native callback exceeding three seconds triggers a restart and the device boots to the system. The browser Worker allows 2.5 seconds for startup and 0.5 seconds for subsequent callbacks. Physical NOTE uses a trusted native execution model where native apps share the system address space. Install packages from authors you trust.

For `NOTE_APP_KEY_BACK` or `KEY_BACK`, call `note_app_handle_back` or `Session::handle_back` after navigating back within the app. Return success without that flag at the root to request the system exit prompt.

The app owns its menus, settings pages, and any Back controls it chooses to display. The full content rectangle is available for app UI and input.

For an explicit exit action, call `note_app_request_exit(call)` or `Session::request_exit()`. When the callback returns successfully, the host closes the instance and returns directly to the Apps overview. The API returns an invalid result during a global Back, suspend, or close callback. Use the Back acknowledgement for app navigation. An unhandled Back at the root opens the system confirmation.

## Pixels and instance memory

- Use `note_app_frame_begin`, `note_app_frame_write`, `note_app_frame_commit`, and `note_app_frame_cancel` in C/C++. Use `Session::frame_begin`, `frame_write`, `frame_commit`, and `frame_cancel` in Rust.
- Frame IDs start at 1 and increase within an instance. A frame can span callbacks using the same ID. The first frame for each layout covers the entire content area. Later frames can update any valid rectangle. Rotation or a change to system bars invalidates staged frames from the old layout.
- Monochrome uses 1 bit per pixel, black 0 and white 1. Four-level gray uses 2 bits per pixel, black 0 and white 3. Pack each row starting with the highest bit. The stride is in bytes and is at least the row's pixel width times bits per pixel, divided by eight and rounded up. The first pixel in the source block maps to the rectangle's left edge at any pixel position. One callback can copy up to 32 blocks totaling 96 KiB. The source buffer can be reused after the copy.
- `commit` submits a candidate frame. The host reports accepted frames by ID with one of `DISPLAYED`, `SUPERSEDED`, `CLOSED`, or `FAILED`. `DISPLAYED` follows the host's panel pipeline acknowledgment. Use this event to confirm display. Cancelled staging writes stay off-screen.
- C/C++ `note_app_alloc` returns a null pointer on failure. Rust `Session::allocate` returns `Result<NonNull<u8>>` with `Error::NoMemory` for insufficient space. Request a nonzero size and a power-of-two alignment up to 4096. Free allocations in a later callback of the same instance, with the original `Layout` in Rust. If allocation fails, release a cache or try smaller blocks.

## System resources, package assets, and foreground services

A successful call queues a request in the callback's output. The host delivers completion through `SERVICE_RESULT`, where the app can submit another request. A callback can queue up to four requests sharing 4096 bytes of output. An individual service returns up to 2048 bytes. C/C++ `note_app_reply` borrows the result. Rust can copy it into caller storage with `Session::copy_service_reply`. Obtain new handles and cursors after leaving the foreground, updating the app, or removing the card.

| Capability | C/C++ | Rust `Session` |
| --- | --- | --- |
| Fonts and icons | `note_app_resource_list`, `note_app_font_glyphs`, `note_app_icon_glyphs` | `resource_list`, `font_glyphs`, `icon_glyphs` |
| Package assets | `note_app_asset_list`, `note_app_asset_stat`, `note_app_asset_read` | `asset_list`, `asset_stat`, `asset_read` |
| SD and app-owned data | `note_app_file` with `NOTE_APP_FILE_*` operations | `file_list`, `file_stat`, `file_read`, `file_write`, `file_truncate`, `file_mkdir`, `file_rename`, `file_remove` |
| HTTP(S) | `note_app_http_open`, `note_app_http_read`, `note_app_http_close`, `note_app_cancel_request` | `http_open`, `http_read`, `http_close`, `cancel_request` |
| PCM audio | `note_app_audio_start`, `note_app_audio_read`, `note_app_audio_write`, `note_app_audio_stop` | `audio_start`, `audio_read` or `audio_read_blocks`, `audio_write` or `audio_write_pcm`, `audio_stop` |
| Clock, accelerometer, and LED | `note_app_clock_read`, `note_app_motion_read`, `note_app_led_set` | `clock_read`, `motion_read`, `led_set` |
| Read-only tasks and memos | `note_app_todo_list`, `note_app_memo_list`, `note_app_memo_read` | `todo_list`, `memo_list`, `memo_read` |
| Lock screen and reminders | `note_app_lock_publish`, `note_app_lock_remove`, `note_app_notify_schedule`, `note_app_notify_cancel` | `lock_publish`, `lock_remove`, `notify_schedule`, `notify_cancel` |
| Short restore state | `note_app_save_state`, `note_app_restore_state` | `save_state`, `restore_state` |

- **Fonts.** The system supplies 16, 20, 24, 32, and 40 pixel fonts at regular and bold weights. Enumerate available icon sizes and use stable `NOTE_APP_ICON_*` or `note_app_sdk::icons` IDs. Request up to 16 Unicode scalars or icon IDs at a time. Continue from the number of IDs the reply consumed. The glyph data includes line height, baseline, bearings, and advance in sixteenths of a pixel. The vertical bearing is positive above the baseline. Bitmap rows start at the highest bit and a set bit represents ink. A different rendered ID indicates fallback. Rendered ID zero indicates no glyph was available.
- **Package assets.** Use paths relative to `assets/`. Query the length and SHA-256, then read up to 2048 bytes at any byte offset. The host checks the bytes it reads. App-owned files resolve under `/app/data/<ID>/` using relative paths and `NOTE_APP_FILE_OWN_DATA` or `FileScope::OwnData`. SD reads and writes transfer up to 2048 bytes at a time. Other card paths resolve from the card root.
- **Network and hardware.** HTTP returns a status code and stream handle. A foreground instance can use one HTTP stream. Read chunks until EOF and close the stream. Pending requests can be cancelled. The device returns redirects as 3xx responses for the app to handle. PCM is 16 kHz, signed 16-bit little-endian mono. Each block contains up to 256 samples and a read can return up to four blocks. A final reply may include data and EOF. Clock results include monotonic milliseconds, a UTC validity flag, UTC seconds, and the offset. Accelerometer results use mg.
- **Lock screen and sleep.** Register items with nonzero source and occurrence IDs and UTC start and end times. Register reminders with nonzero IDs and UTC due times. The system displays a current candidate from the source chosen by the user and handles scheduled wake. On `SUSPEND`, write up to 192 bytes to resume from `START` in the same card session. Normal reboots start at the system. Updating, uninstalling, or removing the card can invalidate the records. Keep long-term data in app-owned files.
- **Errors.** Synchronous returns include Invalid, Inactive, Full, InvalidText, and NoMemory for parameter, session, buffer, or allocation errors. Asynchronous services report statuses including Busy, Limit, NoMemory, Offline, Timeout, Stale, Cancelled, IO, Exhausted, and Uncertain. On Stale, obtain a fresh handle or cursor. On IO or Uncertain, check the destination file and card session before retrying a write. The browser simulator uses virtual SD, sensor, audio, and network fixtures.

## Build and package limits

| Resource | Limit |
| --- | --- |
| `.zxa` | 4 MiB total, 1 MiB per entry, up to 32 entries including the manifest, both payloads, optional icon, and assets. |
| `heap_bytes` | Instance heap from 0 to 512 KiB. The default is 256 KiB and generated examples may use a smaller budget. Actual allocation also depends on available contiguous memory. |
| `wasm_stack_bytes` | 16–128 KiB, aligned to 16 bytes. The default is 32 KiB. |
| `wasm_memory_bytes` | Fixed Wasm linear memory, aligned to 64 KiB and capped at 32 pages, or 2 MiB. It must fit the chosen stack and heap, the 105,816-byte exchange, and any module static data. The function table holds up to 1024 entries. |

The build and packaging tools report the field or payload that exceeds a limit. Rebuild both payloads after changing a budget. The SDK uses the Espressif ELF Loader's official build scripts for the native payload and checks the resulting Xtensa ELF layout. Build with the SDK and keep the packaged payloads intact.
