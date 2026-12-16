#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "lvgl/lvgl.h"
#include "note_app.h"

enum {
    kRows = 32,
    kMaxWidth = 800,
    kTileX = 23,
    kTileY = 107,
    kTileWidth = 149,
    kTileHeight = 69,
};

static lv_display_t* display;
static lv_indev_t* pointer;
static lv_indev_data_t contact;
static lv_obj_t* tile;
static uint8_t* line_buffer;
static uint8_t* packed;
static NoteAppCall* drawing;
static uint32_t frame_id;
static uint32_t frame_started;
static int32_t write_status;
static uint8_t toggled;
static void* pool;

void* note_app_lvgl_pool(size_t size) {
    return size <= LV_MEM_SIZE ? pool : NULL;
}

static void flush(lv_display_t* driver, const lv_area_t* area, uint8_t* luma) {
    uint32_t width = (uint32_t)lv_area_get_width(area);
    uint32_t height = (uint32_t)lv_area_get_height(area);
    uint32_t bits = drawing->pixel_format;
    uint32_t stride = (width * bits + 7) / 8;
    uint32_t luma_stride = lv_draw_buf_width_to_stride(width, LV_COLOR_FORMAT_L8);
    size_t bytes = (size_t)height * stride;
    if (write_status == NOTE_APP_OK && bytes > (kMaxWidth * kRows) / 4u) write_status = NOTE_APP_FULL;
    if (write_status == NOTE_APP_OK) {
        memset(packed, 0, bytes);
        for (uint32_t y = 0; y < height; ++y) {
            for (uint32_t x = 0; x < width; ++x) {
                uint32_t v = luma[y * luma_stride + x] >> (8 - bits);
                uint32_t bit = x * bits;
                packed[y * stride + bit / 8] |= (uint8_t)(v << (8 - bits - bit % 8));
            }
        }
        if (!frame_started) {
            frame_started = 1;
            write_status = note_app_frame_begin(drawing, ++frame_id);
        }
        if (write_status == NOTE_APP_OK) {
            write_status = note_app_frame_write(drawing, frame_id, (uint32_t)area->x1, (uint32_t)area->y1,
                                                width, height, stride, packed, bytes);
        }
    }
    /* The SDK copied the flush bytes. A separate frame event reports display completion. */
    lv_display_flush_ready(driver);
}

static void stop(void) {
    if (pointer) lv_indev_delete(pointer);
    pointer = NULL;
    if (display) lv_display_delete(display);
    display = NULL;
    if (lv_is_initialized()) lv_deinit();
    note_app_free(line_buffer);
    note_app_free(packed);
    note_app_free(pool);
    line_buffer = NULL;
    packed = NULL;
    pool = NULL;
}

static void read_pointer(lv_indev_t* device, lv_indev_data_t* data) {
    (void)device;
    data->point = contact.point;
    data->state = contact.state;
}

static void tile_clicked(lv_event_t* event) {
    (void)event;
    toggled = !toggled;
    lv_obj_set_style_bg_color(tile, toggled ? lv_color_hex(0xaaaaaa) : lv_color_black(), LV_PART_MAIN);
}

static int32_t start(NoteAppCall* call) {
    pool = note_app_alloc(LV_MEM_SIZE, 16);
    line_buffer = (uint8_t*)note_app_alloc(kMaxWidth * kRows, 16);
    packed = (uint8_t*)note_app_alloc((kMaxWidth * kRows) / 4, 16);
    if (!pool || !line_buffer || !packed) {
        stop();
        return NOTE_APP_NO_MEMORY;
    }
    lv_init();
    display = lv_display_create((int32_t)call->width, (int32_t)call->height);
    if (!display) {
        stop();
        return NOTE_APP_NO_MEMORY;
    }
    lv_display_set_color_format(display, LV_COLOR_FORMAT_L8);
    lv_display_set_buffers(display, line_buffer, NULL, kMaxWidth * kRows, LV_DISPLAY_RENDER_MODE_PARTIAL);
    lv_display_set_flush_cb(display, flush);
    pointer = lv_indev_create();
    if (!pointer) {
        stop();
        return NOTE_APP_NO_MEMORY;
    }
    lv_indev_set_type(pointer, LV_INDEV_TYPE_POINTER);
    lv_indev_set_display(pointer, display);
    lv_indev_set_mode(pointer, LV_INDEV_MODE_EVENT);
    lv_indev_set_read_cb(pointer, read_pointer);
    contact.state = LV_INDEV_STATE_RELEASED;
    lv_obj_t* screen = lv_display_get_screen_active(display);
    lv_obj_set_style_bg_color(screen, lv_color_white(), LV_PART_MAIN);
    lv_obj_set_style_bg_opa(screen, LV_OPA_COVER, LV_PART_MAIN);
    lv_obj_set_scrollable(screen, false);
    lv_obj_t* label = lv_label_create(screen);
    lv_label_set_text_static(label, "LVGL");
    lv_obj_set_style_text_font(label, &lv_font_montserrat_24, LV_PART_MAIN);
    lv_obj_set_style_text_color(label, lv_color_black(), LV_PART_MAIN);
    lv_obj_set_pos(label, kTileX, 24);
    lv_obj_t* instruction = lv_label_create(screen);
    lv_label_set_text_static(instruction, "Tap the panel");
    lv_obj_set_style_text_color(instruction, lv_color_black(), LV_PART_MAIN);
    lv_obj_set_pos(instruction, kTileX, 68);
    tile = lv_obj_create(screen);
    lv_obj_remove_style_all(tile);
    lv_obj_set_pos(tile, kTileX, kTileY);
    lv_obj_set_size(tile, kTileWidth, kTileHeight);
    lv_obj_set_style_bg_opa(tile, LV_OPA_COVER, LV_PART_MAIN);
    lv_obj_set_style_bg_color(tile, lv_color_black(), LV_PART_MAIN);
    lv_obj_set_style_border_width(tile, 3, LV_PART_MAIN);
    lv_obj_set_style_border_color(tile, lv_color_black(), LV_PART_MAIN);
    lv_obj_set_clickable(tile, true);
    lv_obj_set_scrollable(tile, false);
    lv_obj_add_event_cb(tile, tile_clicked, LV_EVENT_SHORT_CLICKED, NULL);
    return NOTE_APP_OK;
}

int32_t note_app_on_event(NoteAppCall* call) {
    switch (call->event) {
        case NOTE_APP_START:
            frame_id = 0;
            toggled = 0;
            if (note_app_use_pointer_events(call) != NOTE_APP_OK) return NOTE_APP_INVALID;
            if (start(call) != NOTE_APP_OK) return NOTE_APP_NO_MEMORY;
            (void)note_app_resource_list(call, NOTE_APP_RESOURCE_FONT, NULL);
            break;
        case NOTE_APP_REDRAW:
            lv_display_set_resolution(display, (int32_t)call->width, (int32_t)call->height);
            lv_obj_invalidate(lv_display_get_screen_active(display));
            break;
        case NOTE_APP_TOUCH:
            contact.point.x = (int32_t)call->input_x;
            contact.point.y = (int32_t)call->input_y;
            contact.state = call->input_kind == NOTE_APP_TOUCH_UP || call->input_kind == NOTE_APP_TOUCH_CANCEL
                ? LV_INDEV_STATE_RELEASED : LV_INDEV_STATE_PRESSED;
            if (call->input_kind == NOTE_APP_TOUCH_CANCEL) lv_indev_reset(pointer, NULL);
            lv_indev_read(pointer);
            break;
        case NOTE_APP_SERVICE_RESULT: {
            NoteAppReply reply;
            NoteAppFaceInfo first;
            if (note_app_reply(call, &reply) == NOTE_APP_OK &&
                note_app_decode_face(&reply, 0, &first) == NOTE_APP_OK)
                (void)note_app_log(call, NOTE_APP_LOG_INFO, "System fonts listed");
            return NOTE_APP_OK;
        }
        case NOTE_APP_CLOSE:
            stop();
            return NOTE_APP_OK;
        default:
            return NOTE_APP_OK;
    }
    drawing = call;
    write_status = NOTE_APP_OK;
    frame_started = 0;
    lv_refr_now(display);
    drawing = NULL;
    if (write_status != NOTE_APP_OK) return write_status;
    if (frame_started) return note_app_frame_commit(call, frame_id);
    return NOTE_APP_OK;
}
