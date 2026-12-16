#ifndef NOTE_APP_ABI_H
#define NOTE_APP_ABI_H

#include <stddef.h>
#include <stdint.h>

#define NOTE_APP_ABI_VERSION 4u
#define NOTE_APP_ABI_NAME "note-app-4"
#define NOTE_APP_FRAMEWORK_VERSION 8u
#define NOTE_APP_MIN_FRAMEWORK_VERSION 5u
#define NOTE_APP_MAX_PACKAGE_BYTES 4194304u
#define NOTE_APP_MAX_ENTRY_BYTES 1048576u
#define NOTE_APP_MAX_ENTRIES 32u
#define NOTE_APP_MAX_WASM_PAGES 32u
#define NOTE_APP_MAX_WASM_FUNCTIONS 1024u
#define NOTE_APP_MAX_HEAP_BYTES 524288u
#define NOTE_APP_CALL_SIZE 105816u

#define NOTE_APP_MAX_LOGS 4u
#define NOTE_APP_TEXT_BYTES 64u
#define NOTE_APP_MAX_TIMER_DELAY_MS 2147483647u
#define NOTE_APP_REQUESTS 4u
#define NOTE_APP_PIXEL_BLOCKS 32u
#define NOTE_APP_PIXEL_BYTES 98304u
#define NOTE_APP_RX_BYTES 2048u
#define NOTE_APP_TX_BYTES 4096u
#define NOTE_APP_STATE_BYTES 192u
#define NOTE_APP_RESOURCE_BATCH 16u
#define NOTE_APP_ASSET_PATH_BYTES 121u

enum {
    NOTE_APP_START = 0,
    NOTE_APP_REDRAW = 2,
    NOTE_APP_CLOSE = 3,
    NOTE_APP_TIMER = 4,
    NOTE_APP_SERVICE_RESULT = 5,
    NOTE_APP_TOUCH = 6,
    NOTE_APP_KEY = 7,
    NOTE_APP_SUSPEND = 8,
    NOTE_APP_FRAME_RESULT = 9,
};

enum {
    NOTE_APP_TIMER_NONE = 0,
    NOTE_APP_TIMER_SET = 1,
    NOTE_APP_TIMER_CANCEL = 2,
};

enum {
    NOTE_APP_OK = 0,
    NOTE_APP_INVALID = -1,
    NOTE_APP_INACTIVE = -2,
    NOTE_APP_FULL = -3,
    NOTE_APP_INVALID_TEXT = -4,
    NOTE_APP_NO_MEMORY = -5,
};

enum {
    NOTE_APP_LOG_INFO = 1,
    NOTE_APP_LOG_WARN = 2,
    NOTE_APP_LOG_ERROR = 3,
};

enum {
    NOTE_APP_SERVICE_CANCEL = 1,
    NOTE_APP_FILE_LIST = 0x100,
    NOTE_APP_FILE_STAT,
    NOTE_APP_FILE_READ,
    NOTE_APP_FILE_WRITE,
    NOTE_APP_FILE_TRUNCATE,
    NOTE_APP_FILE_MKDIR,
    NOTE_APP_FILE_RENAME,
    NOTE_APP_FILE_REMOVE,
    NOTE_APP_HTTP_OPEN = 0x200,
    NOTE_APP_HTTP_READ,
    NOTE_APP_HTTP_CLOSE,
    NOTE_APP_AUDIO_START = 0x300,
    NOTE_APP_AUDIO_READ,
    NOTE_APP_AUDIO_WRITE,
    NOTE_APP_AUDIO_STOP,
    NOTE_APP_CLOCK_READ = 0x400,
    NOTE_APP_MOTION_READ,
    NOTE_APP_LED_SET,
    NOTE_APP_TODO_LIST = 0x500,
    NOTE_APP_MEMO_LIST,
    NOTE_APP_MEMO_READ,
    NOTE_APP_LOCK_PUBLISH = 0x600,
    NOTE_APP_LOCK_REMOVE,
    NOTE_APP_NOTIFY_SCHEDULE,
    NOTE_APP_NOTIFY_CANCEL,
    NOTE_APP_RESTORE_STATE,
    NOTE_APP_RESOURCE_LIST = 0x700,
    NOTE_APP_FONT_GLYPHS = 0x701,
    NOTE_APP_ICON_GLYPHS = 0x702,
    NOTE_APP_ASSET_STAT = 0x703,
    NOTE_APP_ASSET_READ = 0x704,
    NOTE_APP_ASSET_LIST = 0x705,
};

enum {
    NOTE_APP_SERVICE_OK = 0,
    NOTE_APP_SERVICE_BUSY = 2,
    NOTE_APP_SERVICE_INVALID = 3,
    NOTE_APP_SERVICE_NOT_FOUND = 4,
    NOTE_APP_SERVICE_NOT_READY = 5,
    NOTE_APP_SERVICE_UNSUPPORTED = 6,
    NOTE_APP_SERVICE_LIMIT = 7,
    NOTE_APP_SERVICE_NO_MEMORY = 8,
    NOTE_APP_SERVICE_OFFLINE = 9,
    NOTE_APP_SERVICE_IO = 10,
    NOTE_APP_SERVICE_STALE = 11,
    NOTE_APP_SERVICE_CANCELLED = 12,
    NOTE_APP_SERVICE_UNCERTAIN = 13,
    NOTE_APP_SERVICE_EXHAUSTED = 14,
    NOTE_APP_SERVICE_TIMEOUT = 15,
};

enum {
    NOTE_APP_FILE_OWN_DATA = 1u,
    NOTE_APP_RESULT_EOF = 1u,
    NOTE_APP_RESULT_DIRECTORY = 2u,
    NOTE_APP_RESULT_UTC_VALID = 4u,
};

enum {
    NOTE_APP_HTTP_GET = 0,
    NOTE_APP_HTTP_POST,
    NOTE_APP_HTTP_PUT,
    NOTE_APP_HTTP_PATCH,
    NOTE_APP_HTTP_DELETE,
    NOTE_APP_HTTP_HEAD,
};

enum {
    NOTE_APP_AUDIO_CAPTURE = 0,
    NOTE_APP_AUDIO_PLAYBACK,
    NOTE_APP_AUDIO_DRAIN = 0,
    NOTE_APP_AUDIO_DISCARD,
};

enum {
    NOTE_APP_LED_OFF = 0,
    NOTE_APP_LED_RED,
    NOTE_APP_LED_GREEN,
    NOTE_APP_LED_BLUE,
    NOTE_APP_LED_AMBER,
};

enum {
    NOTE_APP_ORIENTATION_PORTRAIT = 1,
    NOTE_APP_ORIENTATION_LANDSCAPE,
    NOTE_APP_TOUCH_TAP = 1,
    NOTE_APP_TOUCH_LONG,
    NOTE_APP_TOUCH_DRAG,
    NOTE_APP_TOUCH_DOWN,
    NOTE_APP_TOUCH_MOVE,
    NOTE_APP_TOUCH_UP,
    NOTE_APP_TOUCH_CANCEL,
    NOTE_APP_KEY_UP = 1,
    NOTE_APP_KEY_DOWN,
    NOTE_APP_KEY_CONFIRM,
    NOTE_APP_KEY_BACK,
};

/* Set on START to receive pointer phases instead of coarse gestures. */
#define NOTE_APP_WANT_POINTER_EVENTS 1u
#define NOTE_APP_SET_CHROME 2u
#define NOTE_APP_CHROME_SHIFT 2u
#define NOTE_APP_CHROME_MASK 12u
#define NOTE_APP_CHROME_FULL 0u
#define NOTE_APP_CHROME_STATUS 1u
#define NOTE_APP_CHROME_TITLE 2u
#define NOTE_APP_BACK_HANDLED 16u
#define NOTE_APP_REQUEST_EXIT 64u

enum {
    NOTE_APP_PIXEL_MONO = 1,  /* One bit per pixel. 0 = black, 1 = white. */
    NOTE_APP_PIXEL_GRAY4 = 2, /* Two bits per pixel. 0 = black, 3 = white. */
};

enum {
    NOTE_APP_RESOURCE_FONT = 0,
    NOTE_APP_RESOURCE_ICON = 1,
    NOTE_APP_FONT_REGULAR = 0,
    NOTE_APP_FONT_BOLD = 1,
};

/* System icon codepoints are stable across SDK releases. */
enum {
    NOTE_APP_ICON_CHECK = 0xe000,
    NOTE_APP_ICON_TICK = 0xe001,
    NOTE_APP_ICON_CLOCK = 0xe002,
    NOTE_APP_ICON_CALENDAR = 0xe003,
    NOTE_APP_ICON_REPEAT = 0xe004,
    NOTE_APP_ICON_LEFT = 0xe005,
    NOTE_APP_ICON_RIGHT = 0xe006,
    NOTE_APP_ICON_REFRESH = 0xe007,
    NOTE_APP_ICON_LIST = 0xe008,
    NOTE_APP_ICON_MEMO = 0xe009,
    NOTE_APP_ICON_ASSISTANT = 0xe00a,
    NOTE_APP_ICON_APPS = 0xe00b,
    NOTE_APP_ICON_CLOUD = 0xe00c,
    NOTE_APP_ICON_WIFI = 0xe00d,
    NOTE_APP_ICON_BATTERY = 0xe00e,
    NOTE_APP_ICON_ALERT = 0xe00f,
    NOTE_APP_ICON_MICROPHONE = 0xe010,
    NOTE_APP_ICON_SETTINGS = 0xe011,
    NOTE_APP_ICON_READER = 0xe012,
    NOTE_APP_ICON_FOLDER = 0xe013,
    NOTE_APP_ICON_FILE = 0xe014,
    NOTE_APP_ICON_SCREEN = 0xe015,
    NOTE_APP_ICON_BELL = 0xe016,
    NOTE_APP_ICON_USER = 0xe017,
    NOTE_APP_ICON_INFO = 0xe018,
    NOTE_APP_ICON_FONT = 0xe019,
    NOTE_APP_ICON_PIN = 0xe01a,
    NOTE_APP_ICON_MORE = 0xe01b,
    NOTE_APP_ICON_CLOSE = 0xe01c,
    NOTE_APP_ICON_PLUS = 0xe01d,
    NOTE_APP_ICON_TRASH = 0xe01e,
    NOTE_APP_ICON_COUNTDOWN = 0xe01f,
    NOTE_APP_ICON_POMODORO = 0xe020,
    NOTE_APP_ICON_WIFI_OFF = 0xe021,
    NOTE_APP_ICON_BATTERY_25 = 0xe022,
    NOTE_APP_ICON_BATTERY_50 = 0xe023,
    NOTE_APP_ICON_BATTERY_75 = 0xe024,
    NOTE_APP_ICON_BATTERY_FULL = 0xe025,
    NOTE_APP_ICON_BATTERY_CHARGING = 0xe026,
    NOTE_APP_ICON_WIFI_WEAK = 0xe027,
    NOTE_APP_ICON_WIFI_MEDIUM = 0xe028,
    NOTE_APP_ICON_BATTERY_UNKNOWN = 0xe029,
    NOTE_APP_ICON_TICK_WHITE = 0xe02a,
    NOTE_APP_ICON_MUTE = 0xe02b,
    NOTE_APP_ICON_CLEAN_SCREEN = 0xe02c,
    NOTE_APP_ICON_FILE_TRANSFER = 0xe02d,
    NOTE_APP_ICON_ORIENTATION_LOCK = 0xe02e,
    NOTE_APP_ICON_SPEAKER = 0xe02f,
};

enum {
    NOTE_APP_FRAME_BEGIN = 1u,
    NOTE_APP_FRAME_COMMIT = 2u,
    NOTE_APP_FRAME_CANCEL = 4u,
};

enum {
    NOTE_APP_FRAME_DISPLAYED = 1,
    NOTE_APP_FRAME_SUPERSEDED = 2,
    NOTE_APP_FRAME_CLOSED = 3,
    NOTE_APP_FRAME_FAILED = 4,
};

typedef struct {
    uint32_t op, id, handle;
    int32_t status;
    uint32_t flags, arg0, arg1, arg2, offset, length;
} NoteAppService;

/* RESOURCE_LIST returns arg0 records of this type. baseline_y is measured
 * downwards from the top of the line. All resource records are little-endian. */
typedef struct {
    uint16_t size_px, weight, line_height, baseline_y;
} NoteAppFaceInfo;

/* FONT_GLYPHS and ICON_GLYPHS take up to NOTE_APP_RESOURCE_BATCH u32 IDs in tx.
 * Reply args hold line height, baseline_y, and the number of IDs consumed.
 * Each record is immediately followed by bitmap_bytes bytes, MSB-first 1bpp
 * rows with bit 1 for ink and zero unused low bits. U+FFFD then '?' replace a
 * missing text glyph. rendered_id == 0 means no glyph, even after fallback.
 * Advances are in sixteenths of a pixel. bearing_y is upwards from baseline. */
typedef struct {
    uint32_t requested_id, rendered_id;
    uint16_t width, height, advance_q4;
    int16_t bearing_x, bearing_y;
    uint16_t bitmap_bytes;
} NoteAppGlyphInfo;

typedef struct {
    uint32_t level;
    char text[NOTE_APP_TEXT_BYTES];
} NoteAppLog;

/* Content coordinates are half-open. Packed rows start at their high bit.
 * The source can have padding between rows. offset counts bytes in pixels. */
typedef struct {
    uint32_t x, y, width, height, stride, offset;
} NoteAppPixelBlock;

typedef void* (*NoteAppAlloc)(uint32_t bytes, uint32_t alignment);
typedef void (*NoteAppFree)(void* ptr);

/* Native args[0] points to this block. Wasm exports its linear memory offset.
 * The first committed frame of each layout must cover the content area.
 * A frame may span callbacks. BEGIN opens it, COMMIT publishes it, and
 * CANCEL discards its staging writes. Frame IDs increase within a session.
 * The app may reuse its source block after the SDK has copied it to pixels.
 * FRAME_RESULT reports the terminal status of a committed frame.
 * Native allocator fields are process-local and valid during callbacks.
 * Request offsets index tx and service result offsets index rx. */
typedef struct {
    uint32_t version;
    uint32_t size;
    uint32_t event;
    int32_t result;
    uint32_t width;
    uint32_t height;
    uint32_t layout_generation;
    uint32_t pixel_format;
    uint32_t orientation;
    uint32_t origin_x;
    uint32_t origin_y;
    uint32_t screen_width;
    uint32_t screen_height;
    uint32_t input_kind;
    uint32_t input_x;
    uint32_t input_y;
    uint32_t input_key;
    uint32_t frame_result_id;
    uint32_t frame_result_status;
    uint32_t request_base;
    uint32_t request_limit;
    uint32_t request_count;
    uint32_t block_count;
    uint32_t frame_id;
    uint32_t frame_flags;
    uint32_t timer_op;
    uint32_t timer_delay_ms;
    uint32_t log_count;
    uint32_t native_alloc;
    uint32_t native_free;
    uint32_t heap_limit;
    uint32_t output_flags;
    NoteAppService service_result;
    NoteAppService requests[NOTE_APP_REQUESTS];
    NoteAppLog logs[NOTE_APP_MAX_LOGS];
    NoteAppPixelBlock blocks[NOTE_APP_PIXEL_BLOCKS];
    uint8_t rx[NOTE_APP_RX_BYTES];
    uint8_t tx[NOTE_APP_TX_BYTES];
    uint8_t pixels[NOTE_APP_PIXEL_BYTES];
} NoteAppCall;

#ifdef __cplusplus
#define NOTE_APP_ASSERT static_assert
#else
#define NOTE_APP_ASSERT _Static_assert
#endif

NOTE_APP_ASSERT(sizeof(NoteAppService) == 40 && sizeof(NoteAppLog) == 68 &&
                sizeof(NoteAppPixelBlock) == 24 && sizeof(NoteAppFaceInfo) == 8 &&
                sizeof(NoteAppGlyphInfo) == 20, "Invalid NOTE App field layout");
NOTE_APP_ASSERT(offsetof(NoteAppCall, service_result) == 128 &&
                offsetof(NoteAppCall, requests) == 168 &&
                offsetof(NoteAppCall, logs) == 328 &&
                offsetof(NoteAppCall, blocks) == 600 &&
                offsetof(NoteAppCall, rx) == 1368 &&
                offsetof(NoteAppCall, tx) == 3416 &&
                offsetof(NoteAppCall, pixels) == 7512 &&
                sizeof(NoteAppCall) == NOTE_APP_CALL_SIZE, "Invalid NOTE App call layout");
#undef NOTE_APP_ASSERT

#endif
