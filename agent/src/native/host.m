// The agent's AppKit ground that Blood's `ui` has no call for: the 25 ms tick and the fast wake,
// also inside AppKit's nested loops (a tracking menu, a window being resized), the wait between
// two turns of the UI loop, system appearance changes, and window attributes. Everything runs on
// the main thread.
#import <AppKit/AppKit.h>

// Of `keys.m`: makes the application object.
void spaceman_keys_prepare(void);

// Runs one pump of the agent from inside a nested loop. Answers 0 when it could not: that loop runs
// inside another pump.
typedef uint32_t (*SpacemanPump)(uint64_t pump, uint32_t fast);

// Why the UI loop's wait ended.
enum { DUE_TURN = 1, DUE_TICK = 2, DUE_WAKE = 4 };
// The subtype of the event that ends the wait.
enum { END_WAIT = 0x5350 };

// What changed since the UI loop last asked (`spaceman_host_changes`).
enum { CHANGED_LOOK = 1, CHANGED_REOPEN = 2, CHANGED_DISPLAYS = 4 };

static SpacemanPump g_pump;
static uint64_t g_pump_state;
static CFRunLoopTimerRef g_timer;
static CFRunLoopSourceRef g_wake;
static bool g_waiting;
static uint32_t g_due;
static uint32_t g_changes;

// Gives the UI loop something to do: now if it waits, else at its next wait.
static void due(uint32_t what) {
    bool waits = g_waiting && !g_due;
    g_due |= what;
    if (!waits) return;
    [NSApp postEvent:[NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint
                                   modifierFlags:0 timestamp:0 windowNumber:0 context:nil
                                         subtype:END_WAIT data1:0 data2:0]
             atStart:NO];
}

static void changed(uint32_t what) {
    g_changes |= what;
    due(DUE_TURN);
}

// Of the `spaceman` package's `native/main_wake.c`: the fast wake, from any thread.
void spaceman_main_wake_install(CFRunLoopSourceRef source);
void spaceman_main_wake(void);

// The UI loop pumps the agent itself. It can't while AppKit runs a loop of its own inside one of
// the UI's calls, which shows as another run loop mode, or as a tick that nobody took: the agent
// is pumped from here then, and the windows take what it said when the nested loop ends.
static void pump(uint32_t what) {
    NSRunLoopMode mode = NSRunLoop.currentRunLoop.currentMode;
    bool missed = what & g_due & DUE_TICK;
    if ([mode isEqualToString:NSDefaultRunLoopMode] && !missed) {
        due(what);
    } else if (g_pump) {
        bool ran;
        @autoreleasepool { ran = g_pump(g_pump_state, what == DUE_WAKE); }
        // A wake that found the agent busy goes again as soon as that pump has ended.
        if (!ran) {
            g_due |= what & DUE_WAKE;
        } else if (g_due & DUE_WAKE) {
            g_due &= ~DUE_WAKE;
            spaceman_main_wake();
        }
        g_due |= DUE_TURN;
    }
}

static void follow_pointers(void);
static void on_timer(CFRunLoopTimerRef timer, void *info) {
    (void)timer; (void)info;
    follow_pointers();
    pump(DUE_TICK);
}
static void on_wake(void *info) { (void)info; pump(DUE_WAKE); }

void spaceman_host_start(SpacemanPump nested, uint64_t state, double interval, double tolerance) {
    g_pump = nested;
    g_pump_state = state;
    CFRunLoopSourceContext source = { .perform = on_wake };
    g_wake = CFRunLoopSourceCreate(NULL, 0, &source);
    CFRunLoopAddSource(CFRunLoopGetMain(), g_wake, kCFRunLoopCommonModes);
    spaceman_main_wake_install(g_wake);
    g_timer = CFRunLoopTimerCreate(NULL, CFAbsoluteTimeGetCurrent() + interval, interval, 0, 0, on_timer, NULL);
    CFRunLoopTimerSetTolerance(g_timer, tolerance);
    CFRunLoopAddTimer(CFRunLoopGetMain(), g_timer, kCFRunLoopCommonModes);
}

void spaceman_host_set_tolerance(double tolerance) {
    if (g_timer) CFRunLoopTimerSetTolerance(g_timer, tolerance);
}

void spaceman_host_stop(void) {
    spaceman_main_wake_install(NULL);
    if (g_wake) CFRunLoopSourceInvalidate(g_wake);
    if (g_timer) {
        CFRunLoopTimerInvalidate(g_timer);
        CFRelease(g_timer);
        g_timer = NULL;
    }
    g_pump = NULL;
}

static NSEvent *next_event(NSDate *until, BOOL dequeue) {
    return [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:until inMode:NSDefaultRunLoopMode dequeue:dequeue];
}

// Sleeps until there is something to do or `ms` pass; timers and sources run meanwhile. Answers
// DUE_* flags, none when the time passed. AppKit's own events stay in the queue for `ui`.
uint32_t spaceman_host_wait(uint64_t ms) {
    @autoreleasepool {
        NSEvent *event = nil;
        if (!g_due) {
            g_waiting = true;
            event = next_event(ms ? [NSDate dateWithTimeIntervalSinceNow:(double)ms / 1000.0] : NSDate.distantPast, NO);
            g_waiting = false;
        }
        if (event.type == NSEventTypeApplicationDefined && event.subtype == END_WAIT) {
            next_event(NSDate.distantPast, YES);
            event = nil;
        }
        uint32_t what = g_due | (event ? DUE_TURN : 0);
        g_due = 0;
        return what;
    }
}

@interface SpacemanSystem : NSObject
@end
@implementation SpacemanSystem
- (void)observeValueForKeyPath:(NSString *)path ofObject:(id)object change:(NSDictionary *)change
                       context:(void *)context {
    (void)path; (void)object; (void)change; (void)context;
    changed(CHANGED_LOOK);
}
- (void)displayOptions:(NSNotification *)note { (void)note; changed(CHANGED_LOOK); }
- (void)displays:(NSNotification *)note { (void)note; changed(CHANGED_DISPLAYS); }
- (void)reopen:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    (void)event; (void)reply;
    changed(CHANGED_REOPEN);
}
@end

static SpacemanSystem *g_system;

// Makes this an accessory app (no Dock icon) before `ui` opens its first window, which keeps the
// policy it finds.
void spaceman_host_prepare(void) {
    spaceman_keys_prepare();
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
}

// Watches the system once `ui` has finished launching the application: `finishLaunching` installs
// AppKit's own reopen handler, so ours goes on top of it here.
void spaceman_host_watch(void) {
    g_system = [SpacemanSystem new];
    [NSApp addObserver:g_system forKeyPath:@"effectiveAppearance" options:0 context:NULL];
    [NSWorkspace.sharedWorkspace.notificationCenter
        addObserver:g_system selector:@selector(displayOptions:)
               name:NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification object:nil];
    [NSNotificationCenter.defaultCenter
        addObserver:g_system selector:@selector(displays:)
               name:NSApplicationDidChangeScreenParametersNotification object:nil];
    [NSAppleEventManager.sharedAppleEventManager
        setEventHandler:g_system andSelector:@selector(reopen:reply:)
          forEventClass:kCoreEventClass andEventID:kAEReopenApplication];
}

uint32_t spaceman_host_changes(void) {
    uint32_t changes = g_changes;
    g_changes = 0;
    return changes;
}

uint32_t spaceman_host_is_dark(void) {
    NSAppearance *look = [NSApplication sharedApplication].effectiveAppearance;
    return [[look bestMatchFromAppearancesWithNames:@[ NSAppearanceNameAqua, NSAppearanceNameDarkAqua ]]
        isEqualToString:NSAppearanceNameDarkAqua];
}

uint32_t spaceman_host_reduce_motion(void) {
    return NSWorkspace.sharedWorkspace.accessibilityDisplayShouldReduceMotion;
}

// The first of the user's preferred languages as a UTF-8 tag; answers its length.
uint64_t spaceman_host_language(uint8_t *out, uint64_t cap) {
    @autoreleasepool {
        NSString *tag = [NSUserDefaults.standardUserDefaults stringArrayForKey:@"AppleLanguages"].firstObject;
        NSUInteger used = 0;
        [tag getBytes:out maxLength:cap usedLength:&used encoding:NSUTF8StringEncoding options:0
                range:NSMakeRange(0, tag.length) remainingRange:NULL];
        return used;
    }
}

// Writes the frame of display `at` in AppKit's space (x, y from the main display's bottom left,
// width, height), main display first. Answers its window server number, or 0 past the last.
uint32_t spaceman_host_screen(uint64_t at, float *frame, uint64_t cap) {
    @autoreleasepool {
        NSArray<NSScreen *> *screens = NSScreen.screens;
        if (at >= screens.count || cap < 4) return 0;
        NSRect rect = screens[at].frame;
        frame[0] = (float)rect.origin.x;
        frame[1] = (float)rect.origin.y;
        frame[2] = (float)rect.size.width;
        frame[3] = (float)rect.size.height;
        return [screens[at].deviceDescription[@"NSScreenNumber"] unsignedIntValue];
    }
}

static NSString *text(const uint8_t *bytes, uint64_t len) {
    return [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
}

static NSWindow *window_titled(const uint8_t *title, uint64_t len) {
    NSString *name = text(title, len);
    for (NSWindow *window in NSApp.windows) {
        if ([window.title isEqualToString:name]) return window;
    }
    return nil;
}

// Restores the frame AppKit saved under the window's own title, and saves later ones there.
void spaceman_host_remember_frame(const uint8_t *title, uint64_t len) {
    @autoreleasepool { [window_titled(title, len) setFrameAutosaveName:text(title, len)]; }
}

// Brings the window to the desktop in use when Spaceman activates, instead of macOS going to the
// desktop it was left on, then activates.
void spaceman_host_bring_forward(const uint8_t *title, uint64_t len) {
    @autoreleasepool {
        NSWindow *window = window_titled(title, len);
        window.collectionBehavior |= NSWindowCollectionBehaviorMoveToActiveSpace;
        [NSApp activateIgnoringOtherApps:YES];
        [window makeKeyAndOrderFront:nil];
    }
}

void spaceman_host_dock_icon(uint32_t shown) {
    [NSApp setActivationPolicy:shown ? NSApplicationActivationPolicyRegular : NSApplicationActivationPolicyAccessory];
}

uint32_t spaceman_host_is_key(const uint8_t *title, uint64_t len) {
    @autoreleasepool { return [NSApp.keyWindow.title isEqualToString:text(title, len)]; }
}

// Keeps the window above other apps' windows without activating it, or puts it back.
void spaceman_host_float(const uint8_t *title, uint64_t len, uint32_t floating) {
    @autoreleasepool {
        NSWindow *window = window_titled(title, len);
        if (floating || window.level == NSFloatingWindowLevel) {
            window.level = floating ? NSFloatingWindowLevel : NSNormalWindowLevel;
        }
    }
}

// Panels only some parts of which take the pointer. AppKit has no such window, so each pump lets
// the pointer through while it is outside every part.
@interface SpacemanPanel : NSObject
@property (nonatomic, weak) NSWindow *window;
@property (nonatomic) NSData *takes;
@end
@implementation SpacemanPanel
@end
static NSMutableDictionary<NSString *, SpacemanPanel *> *g_panels;

static void follow_pointer(SpacemanPanel *panel) {
    NSWindow *window = panel.window;
    // A press that began on the panel stays with it until the button is up.
    if (!window.isVisible || (!window.ignoresMouseEvents && NSEvent.pressedMouseButtons)) return;
    NSPoint at = [window convertPointFromScreen:NSEvent.mouseLocation];
    at.y = window.frame.size.height - at.y;
    const float *part = panel.takes.bytes;
    bool inside = false;
    for (NSUInteger i = 0; i < panel.takes.length / (4 * sizeof(float)) && !inside; i++, part += 4) {
        inside = NSPointInRect(at, NSMakeRect(part[0], part[1], part[2], part[3]));
    }
    if (window.ignoresMouseEvents == inside) window.ignoresMouseEvents = !inside;
}

// A panel that lets the pointer through gets no move events, so while one shows the UI loop gets a
// turn whenever the pointer moved.
static void follow_pointers(void) {
    static NSPoint last;
    bool shows = false;
    for (NSString *name in g_panels) {
        follow_pointer(g_panels[name]);
        shows |= g_panels[name].window.isVisible;
    }
    if (!shows || NSEqualPoints(last, NSEvent.mouseLocation)) return;
    last = NSEvent.mouseLocation;
    due(DUE_TURN);
}

// An overlay panel's level, and the parts of it (x, y from the top, width, height each) that take
// the pointer; none at all lets every click through.
void spaceman_host_tune_panel(const uint8_t *title, uint64_t len, int64_t level, const float *takes, uint64_t count) {
    @autoreleasepool {
        if (!g_panels) g_panels = [NSMutableDictionary new];
        NSString *name = text(title, len);
        SpacemanPanel *panel = [SpacemanPanel new];
        panel.window = window_titled(title, len);
        panel.takes = [NSData dataWithBytes:takes length:count * sizeof(float)];
        panel.window.level = level;
        if (count) {
            g_panels[name] = panel;
            follow_pointer(panel);
        } else {
            [g_panels removeObjectForKey:name];
            panel.window.ignoresMouseEvents = YES;
        }
    }
}

// Whether the pointer is on a part of the panel that takes it.
uint32_t spaceman_host_pointer_over(const uint8_t *title, uint64_t len) {
    @autoreleasepool {
        SpacemanPanel *panel = g_panels[text(title, len)];
        if (!panel) return 0;
        follow_pointer(panel);
        return panel.window.isVisible && !panel.window.ignoresMouseEvents;
    }
}

@interface SpacemanMenu : NSObject
@property (nonatomic) NSInteger picked;
@end
@implementation SpacemanMenu
- (void)pick:(NSMenuItem *)item { self.picked = item.tag; }
@end

// Runs a menu at the pointer until it closes, without activating Spaceman.
// `items` is a line an item: its SF Symbol, "1" when checked, and its title, between tabs; an empty
// line is a separator. Answers the picked item, counted from 1, or 0.
uint32_t spaceman_host_popup_menu(const uint8_t *items, uint64_t len) {
    @autoreleasepool {
        SpacemanMenu *target = [SpacemanMenu new];
        NSMenu *menu = [NSMenu new];
        menu.autoenablesItems = NO;
        NSInteger tag = 0;
        for (NSString *line in [text(items, len) componentsSeparatedByString:@"\n"]) {
            NSArray<NSString *> *parts = [line componentsSeparatedByString:@"\t"];
            if (parts.count < 3) {
                [menu addItem:NSMenuItem.separatorItem];
                continue;
            }
            NSMenuItem *item = [[NSMenuItem alloc] initWithTitle:parts[2] action:@selector(pick:) keyEquivalent:@""];
            item.target = target;
            item.tag = ++tag;
            item.image = [NSImage imageWithSystemSymbolName:parts[0] accessibilityDescription:nil];
            item.state = [parts[1] isEqualToString:@"1"] ? NSControlStateValueOn : NSControlStateValueOff;
            [menu addItem:item];
        }
        [menu popUpMenuPositioningItem:nil atLocation:NSEvent.mouseLocation inView:nil];
        return (uint32_t)target.picked;
    }
}

uint32_t spaceman_host_app_running(const uint8_t *bundle, uint64_t len) {
    @autoreleasepool {
        return [NSRunningApplication runningApplicationsWithBundleIdentifier:text(bundle, len)].count > 0;
    }
}

void spaceman_host_alert(const uint8_t *title, uint64_t title_len, const uint8_t *body, uint64_t body_len) {
    @autoreleasepool {
        spaceman_host_prepare();
        [NSApp activateIgnoringOtherApps:YES];
        NSAlert *alert = [NSAlert new];
        alert.messageText = text(title, title_len);
        alert.informativeText = text(body, body_len);
        [alert runModal];
    }
}

// Asks AppKit to end the application, which runs `spaceman`'s termination gate.
void spaceman_host_terminate(void) { [NSApp terminate:nil]; }

// Starts a program without waiting for it.
void spaceman_host_launch(const uint8_t *path, uint64_t path_len, const uint8_t *arg, uint64_t arg_len) {
    @autoreleasepool {
        NSTask *task = [NSTask new];
        task.executableURL = [NSURL fileURLWithPath:text(path, path_len)];
        task.arguments = @[ text(arg, arg_len) ];
        [task launchAndReturnError:NULL];
    }
}
