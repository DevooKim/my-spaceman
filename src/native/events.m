// AppKit's side of input events for src/macos/sys/input_events.blood.
#import <AppKit/AppKit.h>
#include <stdbool.h>

CFStringRef sp_ax_notification(uint32_t index) {
    const CFStringRef names[] = {
        CFSTR("AXWindowCreated"), CFSTR("AXFocusedWindowChanged"), CFSTR("AXUIElementDestroyed"),
        CFSTR("AXMoved"), CFSTR("AXResized"), CFSTR("AXWindowMiniaturized"),
        CFSTR("AXWindowDeminiaturized"), CFSTR("AXTitleChanged")
    };
    return names[index];
}

typedef struct {
    double at;
    uint64_t touching, began;
    bool lifted, identified;
} SpTouches;

bool sp_gesture_touches(CGEventRef event, SpTouches *out, CGPoint *positions, size_t capacity, uint64_t *identities) {
    @autoreleasepool {
        NSEvent *gesture = [NSEvent eventWithCGEvent:event];
        if (!gesture) return false;
        SpTouches touches = {.at = gesture.timestamp, .identified = true};
        for (NSTouch *touch in gesture.allTouches) {
            NSTouchPhase phase = touch.phase;
            if (phase & (NSTouchPhaseEnded | NSTouchPhaseCancelled)) {
                touches.lifted = true;
            } else if (phase & NSTouchPhaseTouching && touches.touching < capacity) {
                if (phase & NSTouchPhaseBegan) touches.began++;
                positions[touches.touching] = touch.normalizedPosition;
                // AppKit compares touch identities with `isEqual:`, so equal identities share a
                // hash (#820).
                id identity = touch.identity;
                if (identity) identities[touches.touching] = [identity hash];
                else touches.identified = false;
                touches.touching++;
            }
        }
        *out = touches;
        return true;
    }
}

uint64_t sp_pressed_mouse_buttons(void) { return NSEvent.pressedMouseButtons; }

bool sp_natural_scrolling(void) {
    @autoreleasepool {
        NSUserDefaults *defaults = NSUserDefaults.standardUserDefaults;
        NSString *key = @"com.apple.swipescrolldirection";
        return ![defaults objectForKey:key] || [defaults boolForKey:key];
    }
}

size_t sp_own_interactive_windows(uint32_t *numbers, size_t capacity) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return 0;
        size_t count = 0;
        for (NSWindow *window in NSApplication.sharedApplication.windows) {
            if (!window.visible || window.ignoresMouseEvents || window.windowNumber < 0) continue;
            if (count < capacity) numbers[count] = (uint32_t)window.windowNumber;
            count++;
        }
        return count;
    }
}
