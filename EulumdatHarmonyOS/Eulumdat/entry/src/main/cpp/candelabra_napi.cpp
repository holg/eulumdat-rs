/*
 * Candelabra's screens for ArkTS: a NAPI module (`libcandelabra_napi.so`)
 * over the C surface of the Rust library (candelabra.h, `cnd_*`). Screens are
 * numbers on the ArkTS side; JSON text goes both ways; pictures and files are
 * ArrayBuffers. Changes a screen makes by itself (a job's result) reach
 * ArkTS through a thread-safe function (the observer is called on a Rust
 * thread).
 */
#include <napi/native_api.h>

#include <atomic>
#include <cstring>
#include <map>
#include <mutex>
#include <string>

#include "candelabra.h"

namespace {

/// Told by Rust (any thread) that a screen changed: one call to ArkTS at a time.
struct Observer {
    napi_threadsafe_function tsfn = nullptr;
    std::atomic<bool> pending{false};
    std::atomic<bool> closed{false};
};

struct Screen {
    CndScreen *screen = nullptr;
    Observer *observer = nullptr; // (never freed: a call may still be under way)
    int busy = 0;                 // reports compiling with it
    bool closed = false;
};

std::mutex g_lock;
std::map<int32_t, Screen> g_screens;
int32_t g_next = 1;

constexpr size_t kMaxArgs = 6;

struct Args {
    napi_value v[kMaxArgs] = {};
    size_t n = kMaxArgs;
};

Args args_of(napi_env env, napi_callback_info info) {
    Args a;
    napi_get_cb_info(env, info, &a.n, a.v, nullptr, nullptr);
    return a;
}

std::string string_arg(napi_env env, napi_value v) {
    size_t len = 0;
    if (napi_get_value_string_utf8(env, v, nullptr, 0, &len) != napi_ok) {
        return "";
    }
    std::string s(len, '\0');
    napi_get_value_string_utf8(env, v, s.data(), len + 1, &len);
    return s;
}

int32_t int_arg(napi_env env, napi_value v) {
    int32_t n = 0;
    napi_get_value_int32(env, v, &n);
    return n;
}

double number_arg(napi_env env, napi_value v) {
    double n = 0;
    napi_get_value_double(env, v, &n);
    return n;
}

bool bool_arg(napi_env env, napi_value v) {
    bool b = false;
    napi_get_value_bool(env, v, &b);
    return b;
}

napi_value undefined(napi_env env) {
    napi_value u;
    napi_get_undefined(env, &u);
    return u;
}

/// A string from Rust, given back after copying.
napi_value string_out(napi_env env, char *s) {
    if (s == nullptr) {
        return undefined(env);
    }
    napi_value out;
    napi_create_string_utf8(env, s, NAPI_AUTO_LENGTH, &out);
    cnd_string_free(s);
    return out;
}

napi_value buffer_of(napi_env env, const uint8_t *data, size_t len) {
    void *place = nullptr;
    napi_value ab;
    napi_create_arraybuffer(env, len, &place, &ab);
    if (len > 0 && place != nullptr) {
        std::memcpy(place, data, len);
    }
    return ab;
}

/// Bytes from Rust, given back after copying.
napi_value bytes_out(napi_env env, CndBytes bytes) {
    napi_value ab = buffer_of(env, bytes.data, bytes.len);
    cnd_bytes_free(bytes);
    return ab;
}

/// An ArrayBuffer's (or a typed array's) bytes.
bool bytes_arg(napi_env env, napi_value v, void **data, size_t *len) {
    bool is = false;
    napi_is_arraybuffer(env, v, &is);
    if (is) {
        return napi_get_arraybuffer_info(env, v, data, len) == napi_ok;
    }
    napi_is_typedarray(env, v, &is);
    if (is) {
        napi_typedarray_type type;
        napi_value buffer;
        size_t offset = 0;
        return napi_get_typedarray_info(env, v, &type, len, data, &buffer, &offset) == napi_ok;
    }
    *data = nullptr;
    *len = 0;
    return false;
}

void set_string(napi_env env, napi_value obj, const char *key, const char *value) {
    napi_value v;
    napi_create_string_utf8(env, value ? value : "", NAPI_AUTO_LENGTH, &v);
    napi_set_named_property(env, obj, key, v);
}

void set_number(napi_env env, napi_value obj, const char *key, double value) {
    napi_value v;
    napi_create_double(env, value, &v);
    napi_set_named_property(env, obj, key, v);
}

/// The screen of an id (null when closed or unknown).
CndScreen *screen_of(napi_env env, napi_value v) {
    int32_t id = int_arg(env, v);
    std::lock_guard<std::mutex> guard(g_lock);
    auto it = g_screens.find(id);
    return it == g_screens.end() || it->second.closed ? nullptr : it->second.screen;
}

// ---- screens

napi_value OpenScreen(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = cnd_open_screen(string_arg(env, a.v[0]).c_str(), string_arg(env, a.v[1]).c_str(),
                                   string_arg(env, a.v[2]).c_str());
    int32_t id = 0;
    if (s != nullptr) {
        std::lock_guard<std::mutex> guard(g_lock);
        id = g_next++;
        g_screens[id].screen = s;
    }
    napi_value out;
    napi_create_int32(env, id, &out);
    return out;
}

void release_observer(Observer *o) {
    if (o != nullptr && !o->closed.exchange(true) && o->tsfn != nullptr) {
        napi_release_threadsafe_function(o->tsfn, napi_tsfn_release);
    }
}

napi_value Close(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    int32_t id = int_arg(env, a.v[0]);
    CndScreen *close = nullptr;
    Observer *observer = nullptr;
    {
        std::lock_guard<std::mutex> guard(g_lock);
        auto it = g_screens.find(id);
        if (it == g_screens.end() || it->second.closed) {
            return undefined(env);
        }
        it->second.closed = true;
        observer = it->second.observer;
        if (it->second.busy == 0) {
            close = it->second.screen;
            g_screens.erase(it);
        }
    }
    if (close != nullptr) {
        cnd_set_observer(close, nullptr, nullptr);
        cnd_close(close);
    }
    release_observer(observer);
    return undefined(env);
}

napi_value Snapshot(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    return s ? string_out(env, cnd_snapshot(s)) : undefined(env);
}

napi_value Dispatch(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    return s ? string_out(env, cnd_dispatch(s, string_arg(env, a.v[1]).c_str())) : undefined(env);
}

napi_value TakeChanges(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    return s ? string_out(env, cnd_take_changes(s)) : undefined(env);
}

napi_value SetEnv(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    return s ? string_out(env, cnd_set_env(s, string_arg(env, a.v[1]).c_str())) : undefined(env);
}

napi_value Give(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    if (s == nullptr) {
        return undefined(env);
    }
    void *data = nullptr;
    size_t len = 0;
    bytes_arg(env, a.v[2], &data, &len);
    return string_out(env, cnd_give(s, string_arg(env, a.v[1]).c_str(), static_cast<const uint8_t *>(data), len));
}

napi_value Working(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    napi_value out;
    napi_get_boolean(env, s != nullptr && cnd_working(s), &out);
    return out;
}

napi_value Resource(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    CndResource r{};
    if (s == nullptr || !cnd_resource(s, string_arg(env, a.v[1]).c_str(), &r)) {
        return undefined(env);
    }
    napi_value obj;
    napi_create_object(env, &obj);
    set_string(env, obj, "mime", r.mime);
    set_string(env, obj, "text", r.text);
    napi_set_named_property(env, obj, "bytes", buffer_of(env, r.bytes.data, r.bytes.len));
    set_number(env, obj, "width", r.width);
    set_number(env, obj, "height", r.height);
    cnd_resource_free(&r);
    return obj;
}

napi_value Rasterize(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    CndImage image{};
    std::string id = string_arg(env, a.v[1]);
    std::string ink = string_arg(env, a.v[4]);
    uint32_t w = static_cast<uint32_t>(number_arg(env, a.v[2]));
    uint32_t h = static_cast<uint32_t>(number_arg(env, a.v[3]));
    if (s == nullptr || !cnd_rasterize(s, id.c_str(), w, h, ink.c_str(), &image)) {
        return undefined(env);
    }
    napi_value obj;
    napi_create_object(env, &obj);
    napi_set_named_property(env, obj, "pixels", bytes_out(env, image.pixels));
    set_number(env, obj, "width", image.width);
    set_number(env, obj, "height", image.height);
    return obj;
}

napi_value PicturePng(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    CndBytes png{};
    if (s == nullptr ||
        !cnd_picture_png(s, string_arg(env, a.v[1]).c_str(), static_cast<float>(number_arg(env, a.v[2])), &png)) {
        return undefined(env);
    }
    return bytes_out(env, png);
}

// ---- the observer

void CallJs(napi_env env, napi_value js, void *context, void * /*data*/) {
    auto *o = static_cast<Observer *>(context);
    o->pending.store(false);
    if (env != nullptr && js != nullptr && !o->closed.load()) {
        napi_value result;
        napi_call_function(env, undefined(env), js, 0, nullptr, &result);
    }
}

extern "C" void OnChanged(void *user) {
    auto *o = static_cast<Observer *>(user);
    if (o->closed.load() || o->pending.exchange(true)) {
        return;
    }
    napi_call_threadsafe_function(o->tsfn, nullptr, napi_tsfn_nonblocking);
}

napi_value SetObserver(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    int32_t id = int_arg(env, a.v[0]);
    CndScreen *s = nullptr;
    Observer *before = nullptr;
    auto *o = new Observer();
    napi_value name;
    napi_create_string_utf8(env, "candelabra-screen-changed", NAPI_AUTO_LENGTH, &name);
    if (napi_create_threadsafe_function(env, a.v[1], nullptr, name, 0, 1, nullptr, nullptr, o, CallJs, &o->tsfn) !=
        napi_ok) {
        delete o;
        return undefined(env);
    }
    {
        std::lock_guard<std::mutex> guard(g_lock);
        auto it = g_screens.find(id);
        if (it != g_screens.end() && !it->second.closed) {
            s = it->second.screen;
            before = it->second.observer;
            it->second.observer = o;
        }
    }
    if (s == nullptr) {
        release_observer(o);
        return undefined(env);
    }
    cnd_set_observer(s, OnChanged, o);
    release_observer(before);
    return undefined(env);
}

// ---- reports (Typst compiled on a worker thread)

struct ReportWork {
    int32_t id = 0;
    std::string typst;
    CndBytes pdf{};
    std::string error;
    bool ok = false;
    napi_deferred deferred = nullptr;
    napi_async_work work = nullptr;
};

void ReportExecute(napi_env /*env*/, void *data) {
    auto *w = static_cast<ReportWork *>(data);
    CndScreen *s = nullptr;
    {
        std::lock_guard<std::mutex> guard(g_lock);
        auto it = g_screens.find(w->id);
        if (it != g_screens.end()) {
            s = it->second.screen;
        }
    }
    if (s == nullptr) {
        w->error = "no screen";
        return;
    }
    char *error = nullptr;
    w->ok = cnd_report(s, w->typst.c_str(), &w->pdf, &error);
    if (error != nullptr) {
        w->error = error;
        cnd_string_free(error);
    }
}

void ReportComplete(napi_env env, napi_status /*status*/, void *data) {
    auto *w = static_cast<ReportWork *>(data);
    CndScreen *close = nullptr;
    {
        std::lock_guard<std::mutex> guard(g_lock);
        auto it = g_screens.find(w->id);
        if (it != g_screens.end() && --it->second.busy == 0 && it->second.closed) {
            close = it->second.screen;
            g_screens.erase(it);
        }
    }
    if (close != nullptr) {
        cnd_set_observer(close, nullptr, nullptr);
        cnd_close(close);
    }
    if (w->ok) {
        napi_resolve_deferred(env, w->deferred, bytes_out(env, w->pdf));
    } else {
        napi_value message;
        napi_create_string_utf8(env, w->error.c_str(), NAPI_AUTO_LENGTH, &message);
        napi_value error;
        napi_create_error(env, nullptr, message, &error);
        napi_reject_deferred(env, w->deferred, error);
    }
    napi_delete_async_work(env, w->work);
    delete w;
}

napi_value Report(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    auto *w = new ReportWork();
    w->id = int_arg(env, a.v[0]);
    w->typst = string_arg(env, a.v[1]);
    {
        std::lock_guard<std::mutex> guard(g_lock);
        auto it = g_screens.find(w->id);
        if (it != g_screens.end()) {
            it->second.busy++;
        }
    }
    napi_value promise;
    napi_create_promise(env, &w->deferred, &promise);
    napi_value name;
    napi_create_string_utf8(env, "candelabra-report", NAPI_AUTO_LENGTH, &name);
    napi_create_async_work(env, nullptr, name, ReportExecute, ReportComplete, w, &w->work);
    napi_queue_async_work(env, w->work);
    return promise;
}

napi_value ReportDone(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    CndScreen *s = screen_of(env, a.v[0]);
    return s ? string_out(env, cnd_report_done(s, bool_arg(env, a.v[1]), string_arg(env, a.v[2]).c_str()))
             : undefined(env);
}

// ---- the app

napi_value Catalog(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    return string_out(env, cnd_screen_catalog(string_arg(env, a.v[0]).c_str(), bool_arg(env, a.v[1])));
}

napi_value AppOpenFile(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    void *data = nullptr;
    size_t len = 0;
    bytes_arg(env, a.v[1], &data, &len);
    return string_out(env,
                      cnd_app_open_file(string_arg(env, a.v[0]).c_str(), static_cast<const uint8_t *>(data), len));
}

napi_value UseProjectFolder(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    cnd_app_use_project_folder(string_arg(env, a.v[0]).c_str(), string_arg(env, a.v[1]).c_str());
    return undefined(env);
}

napi_value SetLanguage(napi_env env, napi_callback_info info) {
    Args a = args_of(env, info);
    cnd_app_set_language(string_arg(env, a.v[0]).c_str());
    return undefined(env);
}

napi_value Protocol(napi_env env, napi_callback_info /*info*/) {
    napi_value out;
    napi_create_uint32(env, cnd_protocol(), &out);
    return out;
}

} // namespace

EXTERN_C_START
static napi_value Init(napi_env env, napi_value exports) {
    napi_property_descriptor desc[] = {
        {"protocol", nullptr, Protocol, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"openScreen", nullptr, OpenScreen, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"close", nullptr, Close, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"snapshot", nullptr, Snapshot, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"dispatch", nullptr, Dispatch, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"takeChanges", nullptr, TakeChanges, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setEnv", nullptr, SetEnv, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"give", nullptr, Give, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"working", nullptr, Working, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"resource", nullptr, Resource, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"rasterize", nullptr, Rasterize, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"picturePng", nullptr, PicturePng, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setObserver", nullptr, SetObserver, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"report", nullptr, Report, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"reportDone", nullptr, ReportDone, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"catalog", nullptr, Catalog, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"appOpenFile", nullptr, AppOpenFile, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"useProjectFolder", nullptr, UseProjectFolder, nullptr, nullptr, nullptr, napi_default, nullptr},
        {"setLanguage", nullptr, SetLanguage, nullptr, nullptr, nullptr, napi_default, nullptr},
    };
    napi_define_properties(env, exports, sizeof(desc) / sizeof(desc[0]), desc);
    return exports;
}
EXTERN_C_END

static napi_module g_module = {
    .nm_version = 1,
    .nm_flags = 0,
    .nm_filename = nullptr,
    .nm_register_func = Init,
    .nm_modname = "candelabra_napi",
    .nm_priv = nullptr,
    .reserved = {0},
};

extern "C" __attribute__((constructor)) void RegisterCandelabraModule(void) { napi_module_register(&g_module); }
