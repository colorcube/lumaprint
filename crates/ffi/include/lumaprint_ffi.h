/* C ABI of lumaprint-ffi (crates/ffi/src/lib.rs) for the KDE shell lumaprint-kde.
 *
 * Commands, actions, queries and canvas events are UTF-8 JSON strings. Strings returned by
 * the library are freed with lp_string_free, images with lp_image_free. Every function is
 * panic-safe and accepts null pointers. Use one handle from one thread only.
 */
#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct LpShell LpShell;

/* width x height pixels, 4 channels (RGBA), bytes_per_channel 1 (8 bit) or 2 (16 bit, native
 * endian), rows without padding. data is null for an empty image, otherwise 8-byte aligned;
 * len is the number of bytes of pixel data. */
typedef struct LpImage {
    uint32_t width;
    uint32_t height;
    uint32_t bytes_per_channel;
    uint8_t* data;
    size_t len;
} LpImage;

LpShell* lp_create(bool persist_settings);
void lp_destroy(LpShell* handle);
void lp_string_free(char* text);
void lp_image_free(LpImage* image);

/* Increases with every change of the model. */
uint64_t lp_generation(LpShell* handle);

/* Engine command (EngineCommand as JSON), e.g. "\"Undo\"" or "{\"SetCopies\":3}". */
bool lp_exec(LpShell* handle, const char* command_json);
/* Shell action (ShellAction as JSON). */
bool lp_action(LpShell* handle, const char* action_json);
/* Named query; args_json may be null. Returns JSON (free with lp_string_free). */
char* lp_query(LpShell* handle, const char* name, const char* args_json);
/* Canvas pointer event as JSON; returns JSON. */
char* lp_canvas_event(LpShell* handle, const char* event_json);

/* 16-bit RGBA sheet preview in the display colour space (canvas surface). */
bool lp_render_sheet(LpShell* handle, uint32_t page, uint32_t dpi, LpImage* out);
/* 8-bit sRGB RGBA sheet thumbnail. */
bool lp_sheet_thumbnail(LpShell* handle, uint32_t page, uint32_t long_px, LpImage* out);
/* 8-bit sRGB RGBA thumbnail of a pool image. */
bool lp_image_thumbnail(LpShell* handle, uint64_t image_id, uint32_t max_w, uint32_t max_h,
                        LpImage* out);

/* Translation of an English UI text into the system language. */
char* lp_tr(const char* english);
char* lp_language(void);
char* lp_version(void);

#ifdef __cplusplus
}
#endif
