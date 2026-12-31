// Carbon's side of src/macos/sys/carbon.blood: input source properties, the registered hotkeys and
// what they heard. Hotkeys are for the main thread only, where Carbon delivers them.
#include <Carbon/Carbon.h>

CFTypeRef sp_input_source_id(TISInputSourceRef source) {
    return TISGetInputSourceProperty(source, kTISPropertyInputSourceID);
}

CFTypeRef sp_input_source_layout(TISInputSourceRef source) {
    return TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
}

// Ends the main loop's wait: `main_wake.c`.
void spaceman_main_wake(void);

// The hotkeys of one signature and their handler.
typedef struct {
    OSType signature;
    EventHandlerRef handler;
    EventHotKeyRef *keys;
    size_t count;
} HotkeySet;

static HotkeySet g_sets[] = {{.signature = 'SPMN'}, {.signature = 'SPCT'}};

// Presses the main loop has not taken yet, oldest first.
static struct {
    EventHotKeyID *ids;
    size_t count, capacity;
} g_pressed;

// Carbon's handler, one per set. Another set's hotkey is left to that set's own handler.
OSStatus sp_hotkey_pressed(EventHandlerCallRef next, EventRef event, void *info) {
    (void)next;
    const HotkeySet *set = info;
    EventHotKeyID id;
    OSStatus status = GetEventParameter(event, kEventParamDirectObject, typeEventHotKeyID, NULL, sizeof id, NULL, &id);
    if (status != noErr || id.signature != set->signature) return eventNotHandledErr;
    if (g_pressed.count == g_pressed.capacity) {
        size_t capacity = g_pressed.capacity ? g_pressed.capacity * 2 : 16;
        g_pressed.ids = reallocf(g_pressed.ids, capacity * sizeof id);
        if (!g_pressed.ids) abort();
        g_pressed.capacity = capacity;
    }
    g_pressed.ids[g_pressed.count++] = id;
    spaceman_main_wake();
    return noErr;
}

HotkeySet *sp_hotkey_set(uint32_t index) { return &g_sets[index]; }

// Installs the set's handler.
OSStatus sp_hotkeys_open(uint32_t index) {
    HotkeySet *set = sp_hotkey_set(index);
    const EventTypeSpec pressed = {kEventClassKeyboard, kEventHotKeyPressed};
    return InstallEventHandler(GetEventDispatcherTarget(), sp_hotkey_pressed, 1, &pressed, set, &set->handler);
}

// Registers one hotkey, delivered as `id` until `sp_hotkeys_close`.
OSStatus sp_hotkeys_register(uint32_t index, uint32_t key_code, uint32_t modifiers, uint32_t id) {
    HotkeySet *set = sp_hotkey_set(index);
    set->keys = reallocf(set->keys, (set->count + 1) * sizeof *set->keys);
    if (!set->keys) abort();
    const EventHotKeyID hotkey = {set->signature, id};
    OSStatus status =
        RegisterEventHotKey(key_code, modifiers, hotkey, GetEventDispatcherTarget(), 0, &set->keys[set->count]);
    if (status == noErr) set->count++;
    return status;
}

// Unregisters the set's hotkeys, then its handler. Does nothing for a set that is not open.
void sp_hotkeys_close(uint32_t index) {
    HotkeySet *set = sp_hotkey_set(index);
    for (size_t at = 0; at < set->count; at++) UnregisterEventHotKey(set->keys[at]);
    free(set->keys);
    set->keys = NULL;
    set->count = 0;
    if (set->handler) RemoveEventHandler(set->handler);
    set->handler = NULL;
}

// Moves up to `capacity` presses to `out`, oldest first, and returns how many.
size_t sp_hotkeys_take(EventHotKeyID *out, size_t capacity) {
    size_t taken = g_pressed.count < capacity ? g_pressed.count : capacity;
    if (!taken) return 0;
    memcpy(out, g_pressed.ids, taken * sizeof *out);
    g_pressed.count -= taken;
    memmove(g_pressed.ids, g_pressed.ids + taken, g_pressed.count * sizeof *out);
    return taken;
}
