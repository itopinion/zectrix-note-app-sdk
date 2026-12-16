#include "note_app_abi.h"

/* The loader rounds the code mapping up to a whole word. Give .rodata
   a word-aligned input even when the application only has strings. */
__attribute__((visibility("hidden"), used, aligned(4), section(".rodata.note_app_abi")))
const uint32_t note_app_native_abi = NOTE_APP_ABI_VERSION;
