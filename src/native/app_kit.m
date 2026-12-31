// AppKit and Foundation calls for src/macos/sys/app_kit.blood. Compiled with ARC: objects leave
// as +1 through CFBridgingRetain, and CFRelease gives them back.
#import <AppKit/AppKit.h>
#import <QuartzCore/QuartzCore.h>
#include <stdbool.h>

static NSRunningApplication *app(const void *app) { return (__bridge NSRunningApplication *)app; }

static NSString *string(const uint8_t *bytes, size_t length) {
    return [[NSString alloc] initWithBytes:bytes length:length encoding:NSUTF8StringEncoding] ?: @"";
}

bool sp_is_main_thread(void) { return NSThread.isMainThread; }

const void *sp_app_with_pid(int32_t pid) {
    @autoreleasepool {
        return CFBridgingRetain([NSRunningApplication runningApplicationWithProcessIdentifier:pid]);
    }
}

const void *sp_frontmost_app(void) {
    @autoreleasepool { return CFBridgingRetain(NSWorkspace.sharedWorkspace.frontmostApplication); }
}

const void *sp_running_apps(void) {
    @autoreleasepool { return CFBridgingRetain(NSWorkspace.sharedWorkspace.runningApplications); }
}

const void *sp_apps_with_bundle_id(const uint8_t *bundle_id, size_t length) {
    @autoreleasepool {
        return CFBridgingRetain([NSRunningApplication runningApplicationsWithBundleIdentifier:string(bundle_id, length)]);
    }
}

int32_t sp_app_pid(const void *of) { return app(of).processIdentifier; }

const void *sp_app_bundle_id(const void *of) {
    @autoreleasepool { return CFBridgingRetain(app(of).bundleIdentifier); }
}

int64_t sp_app_policy(const void *of) { return app(of).activationPolicy; }
bool sp_app_is_hidden(const void *of) { return app(of).hidden; }

bool sp_app_launch_date(const void *of, double *seconds) {
    @autoreleasepool {
        NSDate *date = app(of).launchDate;
        if (!date) return false;
        *seconds = date.timeIntervalSince1970;
        return true;
    }
}

bool sp_app_activate(const void *of, uint64_t options) {
    @autoreleasepool { return [app(of) activateWithOptions:(NSApplicationActivationOptions)options]; }
}

bool sp_app_hide(const void *of) {
    @autoreleasepool { return [app(of) hide]; }
}

bool sp_app_terminate(const void *of) {
    @autoreleasepool { return [app(of) terminate]; }
}

const void *sp_observe_workspace(uint32_t notification, void (*callback)(uint64_t), uint64_t context) {
    @autoreleasepool {
        NSArray<NSNotificationName> *names = @[
            NSWorkspaceDidActivateApplicationNotification, NSWorkspaceActiveSpaceDidChangeNotification,
            NSWorkspaceScreensDidWakeNotification, NSWorkspaceDidHideApplicationNotification,
            NSWorkspaceDidUnhideApplicationNotification, NSWorkspaceDidLaunchApplicationNotification,
            NSWorkspaceDidTerminateApplicationNotification
        ];
        return CFBridgingRetain([NSWorkspace.sharedWorkspace.notificationCenter
            addObserverForName:names[notification]
                        object:nil
                         queue:nil
                    usingBlock:^(NSNotification *posted) {
                      (void)posted;
                      callback(context);
                    }]);
    }
}

void sp_stop_observing_workspace(const void *token) {
    @autoreleasepool {
        [NSWorkspace.sharedWorkspace.notificationCenter removeObserver:(__bridge id)token];
    }
}

typedef struct {
    CGRect frame, visible_frame;
    uint32_t display_id, padding;
} SpScreen;

static uint32_t display_of(NSScreen *screen) {
    NSNumber *number = screen.deviceDescription[@"NSScreenNumber"];
    return [number isKindOfClass:NSNumber.class] ? number.unsignedIntValue : 0;
}

static NSScreen *screen_with(uint32_t display_id) {
    for (NSScreen *screen in NSScreen.screens)
        if (display_of(screen) == display_id) return screen;
    return nil;
}

size_t sp_screens(SpScreen *out, size_t capacity) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return 0;
        // Without an initialized NSApplication (as in the `spaceman displays` CLI), AppKit reports
        // `screensHaveSeparateSpaces == false` and includes secondary displays' menu bars inside
        // `visibleFrame` (#357).
        (void)NSApplication.sharedApplication;
        NSArray<NSScreen *> *screens = NSScreen.screens;
        for (NSUInteger i = 0; i < screens.count && i < capacity; i++)
            out[i] = (SpScreen){screens[i].frame, screens[i].visibleFrame, display_of(screens[i]), 0};
        return screens.count;
    }
}

const void *sp_screen_name(uint32_t display_id) {
    @autoreleasepool { return NSThread.isMainThread ? CFBridgingRetain(screen_with(display_id).localizedName) : NULL; }
}

@interface SpacemanDisplayLinkTarget : NSObject
@end

@implementation SpacemanDisplayLinkTarget {
  @public
    void (*callback)(uint64_t, double, double);
    uint64_t context;
}
- (void)tick:(CADisplayLink *)link {
    callback(context, link.timestamp, link.targetTimestamp);
}
@end

const void *sp_display_link_new(uint32_t display_id, void (*callback)(uint64_t, double, double), uint64_t context) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return NULL;
        NSScreen *screen = (display_id ? screen_with(display_id) : nil) ?: NSScreen.mainScreen;
        if (!screen) return NULL;
        SpacemanDisplayLinkTarget *target = [SpacemanDisplayLinkTarget new];
        target->callback = callback;
        target->context = context;
        CADisplayLink *link = [screen displayLinkWithTarget:target selector:@selector(tick:)];  // retains the target
        link.paused = YES;
        [link addToRunLoop:NSRunLoop.mainRunLoop forMode:NSRunLoopCommonModes];
        return CFBridgingRetain(link);
    }
}

static CADisplayLink *display_link(const void *link) { return (__bridge CADisplayLink *)link; }

void sp_display_link_set_paused(const void *link, bool paused) { display_link(link).paused = paused; }
bool sp_display_link_is_paused(const void *link) { return display_link(link).paused; }
void sp_display_link_invalidate(const void *link) { [display_link(link) invalidate]; }

const void *sp_loctable_strings(const uint8_t *path, size_t path_length, const uint8_t *key, size_t key_length) {
    @autoreleasepool {
        NSURL *url = [NSURL fileURLWithPath:string(path, path_length)];
        NSDictionary *table = [NSDictionary dictionaryWithContentsOfURL:url error:nil];
        if (!table) return NULL;
        NSString *wanted = string(key, key_length);
        NSMutableArray<NSString *> *found = [NSMutableArray array];
        for (id locale in table.allValues) {
            if (![locale isKindOfClass:NSDictionary.class]) continue;
            id text = locale[wanted];
            if ([text isKindOfClass:NSString.class]) [found addObject:text];
        }
        return CFBridgingRetain(found);
    }
}
