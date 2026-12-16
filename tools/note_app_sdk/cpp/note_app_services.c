#include "note_app_services.h"

#include <string.h>

static int32_t simple(NoteAppCall* call, uint32_t op, uint32_t handle, uint32_t arg0, uint32_t* id) {
    NoteAppService request = {.op = op, .handle = handle, .arg0 = arg0};
    return note_app_submit(call, request, NULL, 0, id);
}

static int chunk(uint32_t size) {
    return size && size <= NOTE_APP_RX_BYTES;
}

static int path_valid(NoteAppBytes path, int root_allowed) {
    return (path.size || root_allowed) && path.size <= 768;
}

NoteAppBytes note_app_text(const char* text) {
    return (NoteAppBytes){text, text ? strlen(text) : 0};
}

int32_t note_app_cancel_request(NoteAppCall* call, uint32_t request_id, uint32_t* id) {
    return request_id ? simple(call, NOTE_APP_SERVICE_CANCEL, request_id, 0, id) : NOTE_APP_INVALID;
}

int32_t note_app_file(NoteAppCall* call, const NoteAppFileRequest* file, uint32_t* id) {
    if (!file || file->scope > NOTE_APP_FILE_OWN_DATA ||
        file->op < NOTE_APP_FILE_LIST || file->op > NOTE_APP_FILE_REMOVE ||
        !path_valid(file->path, file->op == NOTE_APP_FILE_LIST || file->op == NOTE_APP_FILE_STAT) ||
        (file->op == NOTE_APP_FILE_READ && !chunk(file->count))) return NOTE_APP_INVALID;
    NoteAppService request = {
        .op = file->op, .flags = file->scope, .arg0 = (uint32_t)file->position,
        .arg1 = (uint32_t)(file->position >> 32), .arg2 = file->count,
    };
    if (file->op == NOTE_APP_FILE_WRITE || file->op == NOTE_APP_FILE_RENAME) {
        const int writing = file->op == NOTE_APP_FILE_WRITE;
        if ((writing && (!file->data.size || file->data.size > NOTE_APP_RX_BYTES)) ||
            (!writing && !path_valid(file->target, 0))) return NOTE_APP_INVALID;
        const uint8_t length[] = {(uint8_t)file->path.size, (uint8_t)(file->path.size >> 8)};
        const NoteAppBytes parts[] = {{length, sizeof length}, file->path, writing ? file->data : file->target};
        return note_app_submit(call, request, parts, 3, id);
    }
    return note_app_submit(call, request, &file->path, 1, id);
}

int32_t note_app_http_open(NoteAppCall* call, const NoteAppHttpRequest* http, uint32_t* id) {
    enum { kMaxHeaders = 12 };
    if (!http || http->method > NOTE_APP_HTTP_HEAD || http->timeout_ms < 500 || http->timeout_ms > 60000 ||
        !http->url.size || http->url.size > UINT16_MAX || http->header_count > kMaxHeaders ||
        (http->header_count && !http->headers)) return NOTE_APP_INVALID;
    const uint8_t start[] = {(uint8_t)http->url.size, (uint8_t)(http->url.size >> 8), (uint8_t)http->header_count, 0};
    uint8_t lengths[kMaxHeaders][4];
    NoteAppBytes parts[3 + 3 * kMaxHeaders] = {{start, sizeof start}, http->url};
    size_t count = 2;
    for (size_t i = 0; i < http->header_count; ++i) {
        const NoteAppHttpHeader* header = &http->headers[i];
        if (!header->name.size || header->name.size > UINT16_MAX || header->value.size > UINT16_MAX)
            return NOTE_APP_INVALID;
        lengths[i][0] = (uint8_t)header->name.size;
        lengths[i][1] = (uint8_t)(header->name.size >> 8);
        lengths[i][2] = (uint8_t)header->value.size;
        lengths[i][3] = (uint8_t)(header->value.size >> 8);
        parts[count++] = (NoteAppBytes){lengths[i], sizeof lengths[i]};
        parts[count++] = header->name;
        parts[count++] = header->value;
    }
    parts[count++] = http->body;
    NoteAppService request = {.op = NOTE_APP_HTTP_OPEN, .arg0 = http->method, .arg1 = http->timeout_ms};
    return note_app_submit(call, request, parts, count, id);
}

int32_t note_app_http_read(NoteAppCall* call, uint32_t stream, uint32_t count, uint32_t* id) {
    return stream && chunk(count) ? simple(call, NOTE_APP_HTTP_READ, stream, count, id) : NOTE_APP_INVALID;
}

int32_t note_app_http_close(NoteAppCall* call, uint32_t stream, uint32_t* id) {
    return stream ? simple(call, NOTE_APP_HTTP_CLOSE, stream, 0, id) : NOTE_APP_INVALID;
}

int32_t note_app_audio_start(NoteAppCall* call, uint32_t mode, uint32_t* id) {
    return mode <= NOTE_APP_AUDIO_PLAYBACK ? simple(call, NOTE_APP_AUDIO_START, 0, mode, id) : NOTE_APP_INVALID;
}

int32_t note_app_audio_read(NoteAppCall* call, uint32_t stream, uint32_t blocks, uint32_t* id) {
    return stream && blocks && blocks <= 4 ?
        simple(call, NOTE_APP_AUDIO_READ, stream, blocks, id) : NOTE_APP_INVALID;
}

int32_t note_app_audio_write(NoteAppCall* call, uint32_t stream, NoteAppBytes pcm, uint32_t* id) {
    if (!stream || !pcm.size || pcm.size > 512 || pcm.size % 2) return NOTE_APP_INVALID;
    NoteAppService request = {.op = NOTE_APP_AUDIO_WRITE, .handle = stream};
    return note_app_submit(call, request, &pcm, 1, id);
}

int32_t note_app_audio_stop(NoteAppCall* call, uint32_t stream, uint32_t mode, uint32_t* id) {
    return stream && mode <= NOTE_APP_AUDIO_DISCARD ?
        simple(call, NOTE_APP_AUDIO_STOP, stream, mode, id) : NOTE_APP_INVALID;
}

int32_t note_app_clock_read(NoteAppCall* call, uint32_t* id) {
    return simple(call, NOTE_APP_CLOCK_READ, 0, 0, id);
}

int32_t note_app_motion_read(NoteAppCall* call, uint32_t* id) {
    return simple(call, NOTE_APP_MOTION_READ, 0, 0, id);
}

int32_t note_app_led_set(NoteAppCall* call, uint32_t color, uint32_t* id) {
    return color <= NOTE_APP_LED_AMBER ? simple(call, NOTE_APP_LED_SET, 0, color, id) : NOTE_APP_INVALID;
}

static uint16_t u16(const uint8_t* p) {
    return (uint16_t)((uint32_t)p[0] | (uint32_t)p[1] << 8);
}

static uint32_t u32(const uint8_t* p) {
    return (uint32_t)u16(p) | (uint32_t)u16(p + 2) << 16;
}

static uint64_t u64(const uint8_t* p) {
    return (uint64_t)u32(p) | (uint64_t)u32(p + 4) << 32;
}

static int success(const NoteAppReply* reply, uint32_t op) {
    return reply && reply->value.op == op && reply->value.status == NOTE_APP_SERVICE_OK;
}

int32_t note_app_decode_clock(const NoteAppReply* reply, NoteAppClock* value) {
    if (!success(reply, NOTE_APP_CLOCK_READ) || !value || reply->data.size != 16 || !reply->data.data)
        return NOTE_APP_INVALID;
    const uint8_t* bytes = reply->data.data;
    *value = (NoteAppClock){
        .utc_valid = (reply->value.flags & NOTE_APP_RESULT_UTC_VALID) != 0,
        .utc_seconds = (int64_t)u64(bytes), .monotonic_ms = u64(bytes + 8),
        .utc_offset_minutes = (int32_t)reply->value.arg0,
    };
    return NOTE_APP_OK;
}

int32_t note_app_decode_motion(const NoteAppReply* reply, NoteAppMotion* value) {
    if (!success(reply, NOTE_APP_MOTION_READ) || !value || reply->data.size != 8 || !reply->data.data)
        return NOTE_APP_INVALID;
    *value = (NoteAppMotion){
        .x_mg = (int32_t)reply->value.arg0, .y_mg = (int32_t)reply->value.arg1,
        .z_mg = (int32_t)reply->value.arg2, .monotonic_ms = u64(reply->data.data),
    };
    return NOTE_APP_OK;
}

static int32_t page(NoteAppCall* call, uint32_t op, uint32_t key, NoteAppCursor cursor, uint32_t* id) {
    NoteAppService request = {
        .op = op, .handle = key, .arg0 = cursor.slot,
        .arg1 = (uint32_t)cursor.revision, .arg2 = (uint32_t)(cursor.revision >> 32)
    };
    return note_app_submit(call, request, NULL, 0, id);
}

int32_t note_app_todo_list(NoteAppCall* call, NoteAppCursor cursor, uint32_t* id) {
    return page(call, NOTE_APP_TODO_LIST, 0, cursor, id);
}

int32_t note_app_memo_list(NoteAppCall* call, NoteAppCursor cursor, uint32_t* id) {
    return page(call, NOTE_APP_MEMO_LIST, 0, cursor, id);
}

int32_t note_app_memo_read(NoteAppCall* call, uint32_t memo, uint32_t offset, uint64_t revision, uint32_t* id) {
    return memo ? page(call, NOTE_APP_MEMO_READ, memo, (NoteAppCursor){offset, revision}, id) : NOTE_APP_INVALID;
}

static int title_valid(NoteAppBytes text) {
    return text.data && text.size && text.size <= 63;
}

int32_t note_app_lock_publish(NoteAppCall* call, uint32_t source, const NoteAppLockOccurrence* item, uint32_t* id) {
    if (!source || !item || !item->occurrence || !title_valid(item->label) || !title_valid(item->title) ||
        item->detail.size > 63) return NOTE_APP_INVALID;
    const uint8_t lengths[] = {(uint8_t)item->label.size, (uint8_t)item->title.size};
    const NoteAppBytes parts[] = {{lengths, sizeof lengths}, item->label, item->title, item->detail};
    NoteAppService request = {
        .op = NOTE_APP_LOCK_PUBLISH, .handle = source, .arg0 = item->starts_utc,
        .arg1 = item->expires_utc, .arg2 = item->occurrence,
    };
    return note_app_submit(call, request, parts, 4, id);
}

int32_t note_app_lock_remove(NoteAppCall* call, uint32_t source, uint32_t occurrence, uint32_t* id) {
    return source ? simple(call, NOTE_APP_LOCK_REMOVE, source, occurrence, id) : NOTE_APP_INVALID;
}

int32_t note_app_notify_schedule(NoteAppCall* call, uint32_t key, const NoteAppNotification* item, uint32_t* id) {
    if (!key || !item || !title_valid(item->title) || item->detail.size > 63) return NOTE_APP_INVALID;
    const uint8_t length = (uint8_t)item->title.size;
    const NoteAppBytes parts[] = {{&length, 1}, item->title, item->detail};
    NoteAppService request = {.op = NOTE_APP_NOTIFY_SCHEDULE, .handle = key, .arg0 = item->due_utc};
    return note_app_submit(call, request, parts, 3, id);
}

int32_t note_app_notify_cancel(NoteAppCall* call, uint32_t key, uint32_t* id) {
    return key ? simple(call, NOTE_APP_NOTIFY_CANCEL, key, 0, id) : NOTE_APP_INVALID;
}

int32_t note_app_resource_list(NoteAppCall* call, uint32_t kind, uint32_t* id) {
    return kind <= 1 ? simple(call, NOTE_APP_RESOURCE_LIST, 0, kind, id) : NOTE_APP_INVALID;
}

static int32_t glyphs(NoteAppCall* call, uint32_t op, uint32_t size, uint32_t weight,
                      const uint32_t* characters, size_t count, uint32_t* id) {
    if (!characters || !count || count > 16 || weight > 1) return NOTE_APP_INVALID;
    /* Both app targets store uint32_t in little-endian order. */
    NoteAppBytes payload = {characters, count * sizeof *characters};
    NoteAppService request = {.op = op, .arg0 = size, .arg1 = weight};
    return note_app_submit(call, request, &payload, 1, id);
}

int32_t note_app_font_glyphs(NoteAppCall* call, uint32_t size, uint32_t weight, const uint32_t* characters,
                             size_t count, uint32_t* id) {
    return glyphs(call, NOTE_APP_FONT_GLYPHS, size, weight, characters, count, id);
}

int32_t note_app_icon_glyphs(NoteAppCall* call, uint32_t size, const uint32_t* icons, size_t count, uint32_t* id) {
    return glyphs(call, NOTE_APP_ICON_GLYPHS, size, 0, icons, count, id);
}

int32_t note_app_decode_face(const NoteAppReply* reply, uint32_t index, NoteAppFaceInfo* face) {
    if (!success(reply, NOTE_APP_RESOURCE_LIST) || !face || !reply->data.data ||
        reply->data.size % 8 || reply->data.size / 8 != reply->value.arg0 || index >= reply->value.arg0)
        return NOTE_APP_INVALID;
    const uint8_t* bytes = (const uint8_t*)reply->data.data + index * 8;
    *face = (NoteAppFaceInfo){u16(bytes), u16(bytes + 2), u16(bytes + 4), u16(bytes + 6)};
    return NOTE_APP_OK;
}

int32_t note_app_decode_glyphs(const NoteAppReply* reply, NoteAppGlyphBatch* batch) {
    if (!(success(reply, NOTE_APP_FONT_GLYPHS) || success(reply, NOTE_APP_ICON_GLYPHS)) ||
        !batch || !reply->data.data || reply->value.arg0 > UINT16_MAX || reply->value.arg1 > UINT16_MAX ||
        !reply->value.arg2 || reply->value.arg2 > 16)
        return NOTE_APP_INVALID;
    *batch = (NoteAppGlyphBatch){(uint16_t)reply->value.arg0, (uint16_t)reply->value.arg1,
                              reply->value.arg2, reply->data};
    return NOTE_APP_OK;
}

int32_t note_app_glyph_next(NoteAppGlyphBatch* batch, NoteAppGlyph* glyph) {
    if (!batch || !glyph || !batch->remaining || !batch->bytes.data || batch->bytes.size < 20)
        return NOTE_APP_INVALID;
    const uint8_t* p = batch->bytes.data;
    const NoteAppGlyphInfo info = {u32(p), u32(p + 4), u16(p + 8), u16(p + 10), u16(p + 12),
                                   (int16_t)u16(p + 14), (int16_t)u16(p + 16), u16(p + 18)};
    size_t length = u16(p + 18);
    if (length != (size_t)((u16(p + 8) + 7) / 8) * u16(p + 10) ||
        length > batch->bytes.size - 20 ||
        (batch->remaining == 1 && length != batch->bytes.size - 20))
        return NOTE_APP_INVALID;
    *glyph = (NoteAppGlyph){info, {p + 20, length}};
    batch->bytes = (NoteAppBytes){p + 20 + length, batch->bytes.size - 20 - length};
    --batch->remaining;
    return NOTE_APP_OK;
}

int32_t note_app_asset_list(NoteAppCall* call, uint32_t index, uint32_t* id) {
    return simple(call, NOTE_APP_ASSET_LIST, 0, index, id);
}

int32_t note_app_asset_stat(NoteAppCall* call, NoteAppBytes path, uint32_t* id) {
    if (!path.size || path.size > NOTE_APP_ASSET_PATH_BYTES) return NOTE_APP_INVALID;
    NoteAppService request = {.op = NOTE_APP_ASSET_STAT};
    return note_app_submit(call, request, &path, 1, id);
}

int32_t note_app_asset_read(NoteAppCall* call, NoteAppBytes path, uint32_t offset, uint32_t count, uint32_t* id) {
    if (!path.size || path.size > NOTE_APP_ASSET_PATH_BYTES || !chunk(count)) return NOTE_APP_INVALID;
    NoteAppService request = {.op = NOTE_APP_ASSET_READ, .arg0 = offset, .arg1 = count};
    return note_app_submit(call, request, &path, 1, id);
}
