if(NOTE_APP_INPUTS)
    include("${NOTE_APP_INPUTS}")
    set(sdk_dir "${CMAKE_CURRENT_LIST_DIR}/../..")
    idf_component_register(SRCS "native_metadata.c" ${NOTE_APP_SOURCES}
        PRIV_INCLUDE_DIRS "${sdk_dir}" "${sdk_dir}/cpp" ${NOTE_APP_INCLUDES})
    set_target_properties(${COMPONENT_LIB} PROPERTIES C_STANDARD 11 CXX_STANDARD 17
                          C_STANDARD_REQUIRED ON CXX_STANDARD_REQUIRED ON)
    target_compile_definitions(${COMPONENT_LIB} PRIVATE ${NOTE_APP_DEFINES})
    target_compile_options(${COMPONENT_LIB} PRIVATE -ffreestanding -fno-jump-tables
        $<$<COMPILE_LANGUAGE:CXX>:-fno-exceptions;-fno-rtti;-fno-threadsafe-statics>)
else()
    idf_component_register(SRCS "app.c" "native_metadata.c" PRIV_INCLUDE_DIRS "../..")
    set_property(SOURCE app.c APPEND PROPERTY OBJECT_DEPENDS
        "${CMAKE_BINARY_DIR}/rust-app.o"
        "${CMAKE_BINARY_DIR}/rust-app.a")
endif()
target_compile_options(${COMPONENT_LIB} PRIVATE -Os)
