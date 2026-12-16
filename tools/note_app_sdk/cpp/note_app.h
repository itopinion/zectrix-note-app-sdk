#ifndef NOTE_APP_H
#define NOTE_APP_H

#include "note_app_abi.h"

#ifdef __cplusplus
extern "C" {
#endif

/* The application supplies this callback. The exchange is borrowed for its duration. */
int32_t note_app_on_event(NoteAppCall* call);

/* Pass the same frame ID to subsequent callbacks if a frame spans callbacks. */
int32_t note_app_frame_begin(NoteAppCall* call, uint32_t id);
int32_t note_app_frame_write(NoteAppCall* call, uint32_t id, uint32_t x, uint32_t y,
                             uint32_t width, uint32_t height, uint32_t stride,
                             const void* pixels, size_t length);
int32_t note_app_frame_commit(NoteAppCall* call, uint32_t id);
int32_t note_app_frame_cancel(NoteAppCall* call, uint32_t id);

int32_t note_app_use_pointer_events(NoteAppCall* call);
int32_t note_app_set_chrome(NoteAppCall* call, uint32_t mode);
int32_t note_app_handle_back(NoteAppCall* call);
/* Request exit to the app overview after this callback returns successfully. */
int32_t note_app_request_exit(NoteAppCall* call);
int32_t note_app_timer_set(NoteAppCall* call, uint32_t delay_ms);
int32_t note_app_timer_cancel(NoteAppCall* call);
int32_t note_app_log(NoteAppCall* call, uint32_t level, const char* text);

typedef struct {
    const void* data;
    size_t size;
} NoteAppBytes;

/* Reply data and saved state borrow the current callback exchange. */
typedef struct {
    NoteAppService value;
    NoteAppBytes data;
} NoteAppReply;

int32_t note_app_reply(const NoteAppCall* call, NoteAppReply* reply);
NoteAppBytes note_app_restore_state(const NoteAppCall* call);
int32_t note_app_save_state(NoteAppCall* call, NoteAppBytes state);

/* Append a request, copying all payload parts. id may be NULL. */
int32_t note_app_submit(NoteAppCall* call, NoteAppService request, const NoteAppBytes* parts,
                        size_t count, uint32_t* id);

/* Use inside note_app_on_event. Alignment is a power of two up to 4096 bytes. */
void* note_app_alloc(size_t size, uint32_t alignment);
void note_app_free(void* pointer);

#ifdef __cplusplus
}
#endif

#include "note_app_services.h"
#endif
