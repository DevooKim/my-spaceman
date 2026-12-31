// SkyLight's private symbolic hotkey functions for src/macos/symbolic_hotkeys.blood, looked up at
// run time: a macOS without them still starts Spaceman.
#include <dispatch/dispatch.h>
#include <dlfcn.h>
#include <stdbool.h>
#include <stdint.h>

// CGError CGSSetSymbolicHotKeyEnabled(CGSSymbolicHotKey, bool) and
// bool CGSIsSymbolicHotKeyEnabled(CGSSymbolicHotKey), unchanged since Mac OS X 10.5.
static int32_t (*g_set_enabled)(uint32_t, bool);
static bool (*g_is_enabled)(uint32_t);

// `name` from the images already loaded (CoreGraphics re-exports SkyLight), else from SkyLight.
static void *symbol(const char *name) {
    void *loaded = dlsym(RTLD_DEFAULT, name);
    if (loaded) return loaded;
    void *skylight =
        dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LAZY | RTLD_LOCAL);
    return skylight ? dlsym(skylight, name) : NULL;
}

bool sp_has_symbolic_hotkeys(void) {
    static dispatch_once_t once;
    dispatch_once(&once, ^{
      g_set_enabled = (int32_t(*)(uint32_t, bool))symbol("CGSSetSymbolicHotKeyEnabled");
      g_is_enabled = (bool (*)(uint32_t))symbol("CGSIsSymbolicHotKeyEnabled");
    });
    return g_set_enabled && g_is_enabled;
}

// Both only after sp_has_symbolic_hotkeys said yes.
int32_t sp_set_symbolic_hotkey(uint32_t hotkey, bool enabled) { return g_set_enabled(hotkey, enabled); }
bool sp_symbolic_hotkey_enabled(uint32_t hotkey) { return g_is_enabled(hotkey); }
