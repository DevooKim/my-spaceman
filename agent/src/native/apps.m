// What `spaceman.agent.apps.AppKit` asks macOS. A text answer goes into the caller's buffer, cut at
// a whole character if it does not fit; a list is one line an app, its fields apart by tabs.
#import <AppKit/AppKit.h>

static NSString *text(const uint8_t *bytes, uint64_t len) {
    return [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
}

static uint64_t answer(NSString *value, uint8_t *out, uint64_t cap) {
    NSUInteger used = 0;
    [value getBytes:out maxLength:cap usedLength:&used encoding:NSUTF8StringEncoding options:0
              range:NSMakeRange(0, value.length) remainingRange:NULL];
    return used;
}

static NSURL *installed(const uint8_t *bundle, uint64_t len) {
    return [NSWorkspace.sharedWorkspace URLForApplicationWithBundleIdentifier:text(bundle, len)];
}

// The app's path and the name Finder shows, apart by a tab; empty when it isn't installed.
uint64_t spaceman_apps_installed(const uint8_t *bundle, uint64_t len, uint8_t *out, uint64_t cap) {
    @autoreleasepool {
        NSString *path = installed(bundle, len).path;
        if (!path) return 0;
        NSString *name = [NSFileManager.defaultManager displayNameAtPath:path];
        return answer([NSString stringWithFormat:@"%@\t%@", path, name], out, cap);
    }
}

uint64_t spaceman_apps_category(const uint8_t *bundle, uint64_t len, uint8_t *out, uint64_t cap) {
    @autoreleasepool {
        NSURL *url = installed(bundle, len);
        id category = url ? [[NSBundle bundleWithURL:url] objectForInfoDictionaryKey:@"LSApplicationCategoryType"] : nil;
        return [category isKindOfClass:NSString.class] ? answer(category, out, cap) : 0;
    }
}

// The running apps: process ID, activation policy, bundle ID, name, path, executable's file name.
uint64_t spaceman_apps_running(uint8_t *out, uint64_t cap) {
    @autoreleasepool {
        NSMutableString *list = [NSMutableString new];
        for (NSRunningApplication *app in NSWorkspace.sharedWorkspace.runningApplications) {
            [list appendFormat:@"%d\t%ld\t%@\t%@\t%@\t%@\n", app.processIdentifier, (long)app.activationPolicy,
                               app.bundleIdentifier ?: @"", app.localizedName ?: @"", app.bundleURL.path ?: @"",
                               app.executableURL.lastPathComponent ?: @""];
        }
        return answer(list, out, cap);
    }
}

uint32_t spaceman_apps_terminate(int32_t pid) {
    @autoreleasepool { return [[NSRunningApplication runningApplicationWithProcessIdentifier:pid] terminate]; }
}
