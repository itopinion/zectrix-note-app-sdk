#include "note_app_abi.h"

__attribute__((visibility("hidden")))
int32_t note_app_dispatch(NoteAppCall* call);

int app_main(int event, char** args) {
    if (!args || !args[0]) return NOTE_APP_INVALID;
    NoteAppCall* call = (NoteAppCall*)args[0];
    if (call->version != NOTE_APP_ABI_VERSION || call->size != sizeof(*call)) {
        return NOTE_APP_INVALID;
    }
    if (call->event != (uint32_t)event) return call->result = NOTE_APP_INVALID;
    return note_app_dispatch(call);
}
