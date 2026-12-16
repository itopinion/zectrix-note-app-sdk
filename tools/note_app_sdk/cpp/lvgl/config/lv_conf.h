#ifndef LV_CONF_H
#define LV_CONF_H

#define LV_COLOR_FORMAT_DEFAULT LV_COLOR_FORMAT_L8
#define LV_USE_OS LV_OS_NONE
#define LV_USE_THEME_DEFAULT 0
#define LV_USE_THEME_SIMPLE 0
#define LV_USE_THEME_MONO 0
#define LV_FONT_MONTSERRAT_24 1
#define LV_USE_STDLIB_MALLOC LV_STDLIB_BUILTIN
#define LV_MEM_SIZE (64u * 1024u)
#define LV_MEM_POOL_INCLUDE "note_app.h"
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
void* note_app_lvgl_pool(size_t size);
#ifdef __cplusplus
}
#endif
#define LV_MEM_POOL_ALLOC(size) note_app_lvgl_pool(size)
#define LV_DRAW_SW_SUPPORT_L8 1
#define LV_DRAW_SW_COMPLEX 0
#define LV_USE_DRAW_SW 1
#endif
