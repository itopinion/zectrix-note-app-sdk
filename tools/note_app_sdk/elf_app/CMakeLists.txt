cmake_minimum_required(VERSION 3.16)
set(COMPONENTS main)
include($ENV{IDF_PATH}/tools/cmake/project.cmake)
project(note_app)
execute_process(COMMAND "${CMAKE_C_COMPILER}" -print-file-name=libc.a
                OUTPUT_VARIABLE note_sdk_libc OUTPUT_STRIP_TRAILING_WHITESPACE)
execute_process(COMMAND "${CMAKE_C_COMPILER}" -print-libgcc-file-name
                OUTPUT_VARIABLE note_sdk_libgcc OUTPUT_STRIP_TRAILING_WHITESPACE)
if(NOT EXISTS "${note_sdk_libc}" OR NOT EXISTS "${note_sdk_libgcc}")
    message(FATAL_ERROR "Missing ESP-IDF Xtensa C runtime libraries")
endif()
if(NOTE_APP_INPUTS)
    execute_process(COMMAND "${CMAKE_C_COMPILER}" -print-file-name=libm.a
                    OUTPUT_VARIABLE note_sdk_libm OUTPUT_STRIP_TRAILING_WHITESPACE)
    # Xtensa GNU ld 2.43 can abort when dropping live/dead literal groups
    # during the shared-object link of a multi-file toolkit. Preserve the
    # input sections and bind definitions locally in the Loader output.
    set(ELF_LIBS "${note_sdk_libm}" "${note_sdk_libc}" "${note_sdk_libgcc}" -Wl,--no-undefined,--no-gc-sections,-Bsymbolic)
else()
    # GNU as records the literal table required by the Xtensa linker.
    set(ELF_LIBS rust-app.o "${note_sdk_libc}" "${note_sdk_libgcc}" rust-app.a)
endif()
list(APPEND ELF_LIBS "-Wl,--undefined=note_app_native_abi")
include("${NOTE_APP_LOADER_DIR}/elf_loader.cmake")
project_elf(note_app)
