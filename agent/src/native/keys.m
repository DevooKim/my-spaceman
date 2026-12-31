// The keyboard as the shortcut recorder and the setup tour's Try it step need it: key codes, before
// the input method and the menu bar read them. `ui` takes AppKit's events off the queue itself and
// sends almost none on, so a local event monitor would hear nothing: the application object is
// where every one of them passes.
#import <AppKit/AppKit.h>

enum { HEAR_NOTHING = 0, HEAR = 1, HEAR_ALONE = 2 };
enum { KEYS_CAP = 32 };

// A press: its key code and modifiers. `code` is NO_KEY when only the modifiers changed.
typedef struct { uint32_t code, modifiers; } Key;
static const uint32_t NO_KEY = UINT32_MAX;

static uint32_t g_hearing;
static Key g_keys[KEYS_CAP];
static uint32_t g_first, g_count;

// Whether `event` ends here instead of going on to `ui`.
static bool hear(NSEvent *event) {
    NSEventType type = event.type;
    if (g_hearing == HEAR_NOTHING) return false;
    if (type != NSEventTypeKeyDown && type != NSEventTypeKeyUp && type != NSEventTypeFlagsChanged) return false;
    if (type != NSEventTypeKeyUp && !(type == NSEventTypeKeyDown && event.isARepeat) && g_count < KEYS_CAP) {
        NSEventModifierFlags flags = event.modifierFlags;
        g_keys[(g_first + g_count++) % KEYS_CAP] = (Key){
            .code = type == NSEventTypeKeyDown ? event.keyCode : NO_KEY,
            .modifiers = (flags & NSEventModifierFlagCommand ? 1 : 0) | (flags & NSEventModifierFlagControl ? 2 : 0)
                | (flags & NSEventModifierFlagOption ? 4 : 0) | (flags & NSEventModifierFlagShift ? 8 : 0),
        };
    }
    return g_hearing == HEAR_ALONE;
}

@interface SpacemanApplication : NSApplication
@end
@implementation SpacemanApplication
- (NSEvent *)nextEventMatchingMask:(NSEventMask)mask untilDate:(NSDate *)until inMode:(NSRunLoopMode)mode
                           dequeue:(BOOL)dequeue {
    NSEvent *event = [super nextEventMatchingMask:mask untilDate:until inMode:mode dequeue:dequeue];
    // The host's wait only peeks; the event passes here again when `ui` takes it.
    while (event && dequeue && hear(event)) {
        event = [super nextEventMatchingMask:mask untilDate:NSDate.distantPast inMode:mode dequeue:YES];
    }
    return event;
}
@end

// Makes the application object. Before anything else asks for `NSApp`.
void spaceman_keys_prepare(void) { [SpacemanApplication sharedApplication]; }

// How key events are heard from now on: not at all, beside `ui`, or instead of it.
void spaceman_keys_listen(uint32_t hearing) {
    if (hearing == HEAR_NOTHING) g_count = 0;
    g_hearing = hearing;
}

// Takes the oldest press heard: its key code and modifiers. Answers 0 when there is none.
uint32_t spaceman_keys_next(uint32_t *out, uint64_t cap) {
    if (!g_count || cap < 2) return 0;
    Key key = g_keys[g_first];
    g_first = (g_first + 1) % KEYS_CAP;
    g_count--;
    out[0] = key.code;
    out[1] = key.modifiers;
    return 1;
}
