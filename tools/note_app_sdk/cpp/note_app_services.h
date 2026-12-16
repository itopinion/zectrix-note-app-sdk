#ifndef NOTE_APP_SERVICES_H
#define NOTE_APP_SERVICES_H

#include "note_app.h"

#ifdef __cplusplus
extern "C" {
#endif

NoteAppBytes note_app_text(const char* text);
int32_t note_app_cancel_request(NoteAppCall* call, uint32_t request_id, uint32_t* id);

/* Use position for byte offsets, truncation size and list cursor.
 * Use count for read size, target for rename, and data for write. */
typedef struct {
    uint32_t op, scope;
    uint64_t position;
    uint32_t count;
    NoteAppBytes path, target, data;
} NoteAppFileRequest;
int32_t note_app_file(NoteAppCall* call, const NoteAppFileRequest* request, uint32_t* id);

typedef struct {
    NoteAppBytes name, value;
} NoteAppHttpHeader;
typedef struct {
    uint32_t method, timeout_ms;
    NoteAppBytes url, body;
    const NoteAppHttpHeader* headers;
    size_t header_count;
} NoteAppHttpRequest;
int32_t note_app_http_open(NoteAppCall* call, const NoteAppHttpRequest* request, uint32_t* id);
int32_t note_app_http_read(NoteAppCall* call, uint32_t stream, uint32_t count, uint32_t* id);
int32_t note_app_http_close(NoteAppCall* call, uint32_t stream, uint32_t* id);

int32_t note_app_audio_start(NoteAppCall* call, uint32_t mode, uint32_t* id);
int32_t note_app_audio_read(NoteAppCall* call, uint32_t stream, uint32_t blocks, uint32_t* id);
int32_t note_app_audio_write(NoteAppCall* call, uint32_t stream, NoteAppBytes pcm16le, uint32_t* id);
int32_t note_app_audio_stop(NoteAppCall* call, uint32_t stream, uint32_t mode, uint32_t* id);
int32_t note_app_clock_read(NoteAppCall* call, uint32_t* id);
int32_t note_app_motion_read(NoteAppCall* call, uint32_t* id);
int32_t note_app_led_set(NoteAppCall* call, uint32_t color, uint32_t* id);

typedef struct {
    uint32_t utc_valid;
    int64_t utc_seconds;
    uint64_t monotonic_ms;
    int32_t utc_offset_minutes;
} NoteAppClock;
typedef struct {
    int32_t x_mg, y_mg, z_mg;
    uint64_t monotonic_ms;
} NoteAppMotion;
int32_t note_app_decode_clock(const NoteAppReply* reply, NoteAppClock* value);
int32_t note_app_decode_motion(const NoteAppReply* reply, NoteAppMotion* value);

typedef struct {
    uint32_t slot;
    uint64_t revision;
} NoteAppCursor;
int32_t note_app_todo_list(NoteAppCall* call, NoteAppCursor cursor, uint32_t* id);
int32_t note_app_memo_list(NoteAppCall* call, NoteAppCursor cursor, uint32_t* id);
int32_t note_app_memo_read(NoteAppCall* call, uint32_t memo, uint32_t offset,
                           uint64_t revision, uint32_t* id);

typedef struct {
    uint32_t occurrence, starts_utc, expires_utc;
    NoteAppBytes label, title, detail;
} NoteAppLockOccurrence;
typedef struct {
    uint32_t due_utc;
    NoteAppBytes title, detail;
} NoteAppNotification;
int32_t note_app_lock_publish(NoteAppCall* call, uint32_t source, const NoteAppLockOccurrence* item, uint32_t* id);
int32_t note_app_lock_remove(NoteAppCall* call, uint32_t source, uint32_t occurrence, uint32_t* id);
int32_t note_app_notify_schedule(NoteAppCall* call, uint32_t key, const NoteAppNotification* item, uint32_t* id);
int32_t note_app_notify_cancel(NoteAppCall* call, uint32_t key, uint32_t* id);

int32_t note_app_resource_list(NoteAppCall* call, uint32_t kind, uint32_t* id);
int32_t note_app_font_glyphs(NoteAppCall* call, uint32_t size_px, uint32_t weight, const uint32_t* characters,
                             size_t count, uint32_t* id);
int32_t note_app_icon_glyphs(NoteAppCall* call, uint32_t size_px, const uint32_t* ids, size_t count, uint32_t* id);
int32_t note_app_decode_face(const NoteAppReply* reply, uint32_t index, NoteAppFaceInfo* face);

typedef struct {
    NoteAppGlyphInfo info;
    NoteAppBytes bitmap;
} NoteAppGlyph;
typedef struct {
    uint16_t line_height, baseline;
    uint32_t remaining;
    NoteAppBytes bytes;
} NoteAppGlyphBatch;
int32_t note_app_decode_glyphs(const NoteAppReply* reply, NoteAppGlyphBatch* batch);
int32_t note_app_glyph_next(NoteAppGlyphBatch* batch, NoteAppGlyph* glyph);

int32_t note_app_asset_list(NoteAppCall* call, uint32_t index, uint32_t* id);
int32_t note_app_asset_stat(NoteAppCall* call, NoteAppBytes path, uint32_t* id);
int32_t note_app_asset_read(NoteAppCall* call, NoteAppBytes path, uint32_t offset, uint32_t count, uint32_t* id);

#ifdef __cplusplus
}
#endif
#endif
