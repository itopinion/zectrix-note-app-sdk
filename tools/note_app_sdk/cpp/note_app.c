#include "note_app.h"

#include <string.h>

#if defined(__wasm__)
#include <malloc.h>
#include <stdlib.h>
#endif

static NoteAppCall* current;
static uint32_t pixel_end;
static size_t tx_end;
static uint8_t active;

static int32_t select_frame(NoteAppCall* call, uint32_t id) {
    if (!call || call != current || !id || (call->frame_id && call->frame_id != id) ||
        call->event == NOTE_APP_CLOSE || call->event == NOTE_APP_SUSPEND ||
        (call->frame_flags & (NOTE_APP_FRAME_COMMIT | NOTE_APP_FRAME_CANCEL))) return NOTE_APP_INVALID;
    call->frame_id = id;
    return NOTE_APP_OK;
}

int32_t note_app_frame_begin(NoteAppCall* call, uint32_t id) {
    if (!call || call->frame_id || select_frame(call, id) != NOTE_APP_OK) return NOTE_APP_INVALID;
    call->frame_flags = NOTE_APP_FRAME_BEGIN;
    return NOTE_APP_OK;
}

int32_t note_app_frame_write(NoteAppCall* call, uint32_t id, uint32_t x, uint32_t y,
                             uint32_t width, uint32_t height, uint32_t stride,
                             const void* pixels, size_t length) {
    if (!call || !pixels || !width || !height || x >= call->width || width > call->width - x ||
        y >= call->height || height > call->height - y ||
        (call->pixel_format != NOTE_APP_PIXEL_MONO && call->pixel_format != NOTE_APP_PIXEL_GRAY4)) {
        return NOTE_APP_INVALID;
    }
    uint64_t row_bytes = ((uint64_t)width * call->pixel_format + 7u) / 8u;
    if (stride < row_bytes) return NOTE_APP_INVALID;
    uint64_t block_bytes = (uint64_t)(height - 1) * stride + row_bytes;
    if (block_bytes > length) return NOTE_APP_INVALID;
    if (call->block_count >= NOTE_APP_PIXEL_BLOCKS || block_bytes > NOTE_APP_PIXEL_BYTES - pixel_end) {
        return NOTE_APP_FULL;
    }
    if (select_frame(call, id) != NOTE_APP_OK) return NOTE_APP_INVALID;
    NoteAppPixelBlock block = {x, y, width, height, stride, pixel_end};
    memcpy(call->pixels + pixel_end, pixels, (size_t)block_bytes);
    call->blocks[call->block_count++] = block;
    pixel_end += (uint32_t)block_bytes;
    return NOTE_APP_OK;
}

int32_t note_app_frame_commit(NoteAppCall* call, uint32_t id) {
    if (select_frame(call, id) != NOTE_APP_OK) return NOTE_APP_INVALID;
    call->frame_flags |= NOTE_APP_FRAME_COMMIT;
    return NOTE_APP_OK;
}

int32_t note_app_frame_cancel(NoteAppCall* call, uint32_t id) {
    if (select_frame(call, id) != NOTE_APP_OK) return NOTE_APP_INVALID;
    if (call->frame_flags & NOTE_APP_FRAME_BEGIN) {
        call->frame_id = 0;
        call->frame_flags = 0;
    } else {
        call->frame_flags = NOTE_APP_FRAME_CANCEL;
    }
    call->block_count = 0;
    pixel_end = 0;
    return NOTE_APP_OK;
}

int32_t note_app_use_pointer_events(NoteAppCall* call) {
    if (!call || call != current || call->event != NOTE_APP_START) return NOTE_APP_INVALID;
    call->output_flags |= NOTE_APP_WANT_POINTER_EVENTS;
    return NOTE_APP_OK;
}

int32_t note_app_set_chrome(NoteAppCall* call, uint32_t mode) {
    if (!call || call != current || mode > NOTE_APP_CHROME_TITLE ||
        call->event == NOTE_APP_CLOSE || call->event == NOTE_APP_SUSPEND) return NOTE_APP_INVALID;
    call->output_flags = (call->output_flags & ~(NOTE_APP_SET_CHROME | NOTE_APP_CHROME_MASK)) |
        NOTE_APP_SET_CHROME | (mode << NOTE_APP_CHROME_SHIFT);
    return NOTE_APP_OK;
}

int32_t note_app_handle_back(NoteAppCall* call) {
    if (!call || call != current || call->event != NOTE_APP_KEY ||
        call->input_key != NOTE_APP_KEY_BACK) return NOTE_APP_INVALID;
    call->output_flags |= NOTE_APP_BACK_HANDLED;
    return NOTE_APP_OK;
}

int32_t note_app_request_exit(NoteAppCall* call) {
    if (!call || call != current || call->event == NOTE_APP_CLOSE || call->event == NOTE_APP_SUSPEND ||
        (call->event == NOTE_APP_KEY && call->input_key == NOTE_APP_KEY_BACK)) return NOTE_APP_INVALID;
    call->output_flags |= NOTE_APP_REQUEST_EXIT;
    return NOTE_APP_OK;
}

int32_t note_app_timer_set(NoteAppCall* call, uint32_t delay_ms) {
    if (!call || call != current || call->event == NOTE_APP_CLOSE ||
        call->event == NOTE_APP_SUSPEND || !delay_ms ||
        delay_ms > NOTE_APP_MAX_TIMER_DELAY_MS) return NOTE_APP_INVALID;
    call->timer_op = NOTE_APP_TIMER_SET;
    call->timer_delay_ms = delay_ms;
    return NOTE_APP_OK;
}

int32_t note_app_timer_cancel(NoteAppCall* call) {
    if (!call || call != current || call->event == NOTE_APP_CLOSE ||
        call->event == NOTE_APP_SUSPEND) return NOTE_APP_INVALID;
    call->timer_op = NOTE_APP_TIMER_CANCEL;
    call->timer_delay_ms = 0;
    return NOTE_APP_OK;
}

int32_t note_app_log(NoteAppCall* call, uint32_t level, const char* text) {
    if (!call || call != current || !text || level < NOTE_APP_LOG_INFO || level > NOTE_APP_LOG_ERROR)
        return NOTE_APP_INVALID;
    if (call->log_count >= NOTE_APP_MAX_LOGS) return NOTE_APP_FULL;
    size_t length = 0;
    while (length < NOTE_APP_TEXT_BYTES && text[length]) ++length;
    if (!length || length == NOTE_APP_TEXT_BYTES) return NOTE_APP_INVALID_TEXT;
    NoteAppLog* entry = &call->logs[call->log_count++];
    entry->level = level;
    memcpy(entry->text, text, length + 1);
    return NOTE_APP_OK;
}

int32_t note_app_reply(const NoteAppCall* call, NoteAppReply* reply) {
    if (!call || call != current || !reply || call->event != NOTE_APP_SERVICE_RESULT)
        return NOTE_APP_INVALID;
    const NoteAppService* value = &call->service_result;
    if (!value->op || !value->id || value->status < 0 || value->status == 1 ||
        value->offset > NOTE_APP_RX_BYTES || value->length > NOTE_APP_RX_BYTES - value->offset)
        return NOTE_APP_INVALID;
    reply->value = *value;
    reply->data.data = call->rx + value->offset;
    reply->data.size = value->length;
    return NOTE_APP_OK;
}

NoteAppBytes note_app_restore_state(const NoteAppCall* call) {
    if (!call || call != current || call->event != NOTE_APP_START ||
        call->service_result.op != NOTE_APP_RESTORE_STATE ||
        call->service_result.length > NOTE_APP_STATE_BYTES)
        return (NoteAppBytes){NULL, 0};
    return (NoteAppBytes){call->rx, call->service_result.length};
}

int32_t note_app_save_state(NoteAppCall* call, NoteAppBytes state) {
    if (!call || call != current || call->event != NOTE_APP_SUSPEND ||
        (!state.data && state.size) || state.size > NOTE_APP_STATE_BYTES) return NOTE_APP_INVALID;
    if (state.size) memcpy(call->tx, state.data, state.size);
    call->service_result = (NoteAppService){0};
    call->service_result.length = state.size;
    return NOTE_APP_OK;
}

int32_t note_app_submit(NoteAppCall* call, NoteAppService request, const NoteAppBytes* parts,
                        size_t count, uint32_t* id) {
    if (!call || call != current || (!parts && count) || !request.op ||
        call->event == NOTE_APP_SUSPEND || call->event == NOTE_APP_CLOSE) return NOTE_APP_INVALID;
    const uint32_t slot = call->request_count;
    if (slot >= NOTE_APP_REQUESTS || slot >= call->request_limit ||
        !call->request_base || call->request_base > UINT32_MAX - slot) return NOTE_APP_FULL;
    size_t end = tx_end;
    for (size_t i = 0; i < count; ++i) {
        if (!parts[i].data && parts[i].size) return NOTE_APP_INVALID;
        if (parts[i].size > NOTE_APP_TX_BYTES - end) return NOTE_APP_FULL;
        end += parts[i].size;
    }
    request.id = call->request_base + slot;
    request.status = 0;
    request.offset = tx_end;
    request.length = end - tx_end;
    for (size_t i = 0; i < count; ++i) {
        if (parts[i].size) memcpy(call->tx + tx_end, parts[i].data, parts[i].size);
        tx_end += parts[i].size;
    }
    call->requests[slot] = request;
    ++call->request_count;
    if (id) *id = request.id;
    return NOTE_APP_OK;
}

void* note_app_alloc(size_t size, uint32_t alignment) {
    if (!current || !size || size > current->heap_limit || !alignment || alignment > 4096 ||
        (alignment & (alignment - 1))) return NULL;
#if defined(__wasm__)
    return memalign(alignment, size);
#else
    if (!current->native_alloc) return NULL;
    NoteAppAlloc allocate = (NoteAppAlloc)(uintptr_t)current->native_alloc;
    return allocate((uint32_t)size, alignment);
#endif
}

void note_app_free(void* pointer) {
    if (!current || !pointer) return;
#if defined(__wasm__)
    free(pointer);
#else
    if (current->native_free) {
        NoteAppFree release = (NoteAppFree)(uintptr_t)current->native_free;
        release(pointer);
    }
#endif
}

static int32_t dispatch(NoteAppCall* call, uint32_t event) {
    if (call->version != NOTE_APP_ABI_VERSION || call->size != sizeof(*call)) return NOTE_APP_INVALID;
    if (event != call->event || event > NOTE_APP_FRAME_RESULT || event == 1 || current) {
        return call->result = NOTE_APP_INVALID;
    }
    const int starting = event == NOTE_APP_START;
    if (starting == (active != 0)) return call->result = starting ? NOTE_APP_INVALID : NOTE_APP_INACTIVE;
    current = call;
    pixel_end = 0;
    tx_end = 0;
    int32_t result = note_app_on_event(call);
    current = NULL;
    if (event == NOTE_APP_CLOSE) active = 0;
    if (starting && result == NOTE_APP_OK) active = 1;
    return call->result = result;
}

#if defined(__wasm__)
static NoteAppCall exchange;

NoteAppCall* note_app_buffer(void) {
    return &exchange;
}

int32_t note_app_run(void) {
    return dispatch(&exchange, exchange.event);
}
#else
int app_main(int event, char** args) {
    if (!args || !args[0]) return NOTE_APP_INVALID;
    return dispatch((NoteAppCall*)args[0], (uint32_t)event);
}
#endif
