/* dlmalloc grows into the per-project fixed heap without a browser import. */
#include <errno.h>
#include <stddef.h>
#include <stdint.h>

extern unsigned char __heap_base;

static size_t used;
static int runtime_errno;

int* __errno_location(void) {
    return &runtime_errno;
}

void* sbrk(intptr_t increment) {
    const size_t mapped = __builtin_wasm_memory_size(0) * 65536u;
    const size_t base = (size_t)&__heap_base;
    if ((increment < 0 && 0u - (uintptr_t)increment > used) ||
        (increment > 0 && ((uintptr_t)increment > NOTE_APP_HEAP_BYTES - used ||
                          base + used + (uintptr_t)increment > mapped))) {
        runtime_errno = ENOMEM;
        return (void*)(intptr_t)-1;
    }
    uint8_t* previous = &__heap_base + used;
    used += (size_t)increment;
    return previous;
}
