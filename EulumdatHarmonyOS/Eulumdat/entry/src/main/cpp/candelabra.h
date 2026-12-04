/*
 * The screens of Candelabra as C (`cnd_*`): crates/eulumdat-app-ffi/src/c_abi.rs.
 * JSON text in and out (docs/ui-protocol.md). Strings and bytes handed out are
 * the caller's: give them back with cnd_string_free / cnd_bytes_free /
 * cnd_resource_free.
 */
#ifndef CANDELABRA_H
#define CANDELABRA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct CndScreen CndScreen;

typedef struct {
    uint8_t *data;
    size_t len;
} CndBytes;

typedef struct {
    char *mime;
    char *text;
    CndBytes bytes;
    uint32_t width;
    uint32_t height;
} CndResource;

typedef struct {
    CndBytes pixels; /* straight RGBA */
    uint32_t width;
    uint32_t height;
} CndImage;

void cnd_string_free(char *s);
void cnd_bytes_free(CndBytes bytes);
uint32_t cnd_protocol(void);

CndScreen *cnd_open_screen(const char *route, const char *env, const char *link);
void cnd_close(CndScreen *s);
char *cnd_snapshot(const CndScreen *s);
char *cnd_dispatch(const CndScreen *s, const char *event);
char *cnd_take_changes(const CndScreen *s);
char *cnd_set_env(const CndScreen *s, const char *env);
char *cnd_give(const CndScreen *s, const char *name, const uint8_t *data, size_t len);
bool cnd_working(const CndScreen *s);
char *cnd_link(const CndScreen *s);

bool cnd_resource(const CndScreen *s, const char *id, CndResource *out);
void cnd_resource_free(CndResource *r);
bool cnd_rasterize(const CndScreen *s, const char *id, uint32_t width, uint32_t height, const char *ink,
                   CndImage *out);
bool cnd_picture_png(const CndScreen *s, const char *id, float scale, CndBytes *out);

void cnd_set_observer(const CndScreen *s, void (*changed)(void *user), void *user);

bool cnd_report(const CndScreen *s, const char *typst, CndBytes *out, char **error);
char *cnd_report_done(const CndScreen *s, bool ok, const char *error);

char *cnd_screen_catalog(const char *env, bool developer);
char *cnd_app_open_file(const char *name, const uint8_t *data, size_t len);
void cnd_app_use_project_folder(const char *folder, const char *lang);
void cnd_app_set_language(const char *lang);

#ifdef __cplusplus
}
#endif

#endif
