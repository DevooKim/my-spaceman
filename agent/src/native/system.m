// Small things Settings and the setup tour ask of macOS.
#import <AppKit/AppKit.h>
#include <libproc.h>
#include <mach/mach.h>

static NSString *text(const uint8_t *bytes, uint64_t len) {
    return [[NSString alloc] initWithBytes:bytes length:len encoding:NSUTF8StringEncoding];
}

// Plays one of macOS's alert sounds at `volume` out of 1. There is one shared sound per name, so a
// quick second one starts it over.
void spaceman_system_play(const uint8_t *name, uint64_t len, float volume) {
    @autoreleasepool {
        NSSound *sound = [NSSound soundNamed:text(name, len)];
        [sound stop];
        sound.volume = volume;
        [sound play];
    }
}

// Shows the file in Finder, or opens its folder while there is no file yet.
void spaceman_system_reveal(const uint8_t *path, uint64_t len) {
    @autoreleasepool {
        NSURL *file = [NSURL fileURLWithPath:text(path, len)];
        if (![file checkResourceIsReachableAndReturnError:NULL]) {
            [NSWorkspace.sharedWorkspace openURL:file.URLByDeletingLastPathComponent];
            return;
        }
        [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[ file ]];
    }
}

// This process's memory footprint in bytes, as Activity Monitor counts it; 0 when macOS won't say.
uint64_t spaceman_system_footprint(void) {
    task_vm_info_data_t info;
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    kern_return_t result = task_info(mach_task_self(), TASK_VM_INFO, (task_info_t)&info, &count);
    return result == KERN_SUCCESS ? info.phys_footprint : 0;
}

// How many files this process has open; 0 when macOS won't say.
uint64_t spaceman_system_open_files(void) {
    int room = proc_pidinfo(getpid(), PROC_PIDLISTFDS, 0, NULL, 0);
    if (room <= 0) return 0;
    void *list = malloc((size_t)room);
    int used = list ? proc_pidinfo(getpid(), PROC_PIDLISTFDS, 0, list, room) : 0;
    free(list);
    return used > 0 ? (uint64_t)used / sizeof(struct proc_fdinfo) : 0;
}

static NSUserDefaults *window_manager(void) {
    return [[NSUserDefaults alloc] initWithSuiteName:@"com.apple.WindowManager"];
}

// macOS's own window switches: 1 on, 0 off, -1 never touched.
int32_t spaceman_system_switch(const uint8_t *key, uint64_t len) {
    @autoreleasepool {
        NSUserDefaults *defaults = window_manager();
        NSString *name = text(key, len);
        return [defaults objectForKey:name] ? [defaults boolForKey:name] : -1;
    }
}

void spaceman_system_switch_off(const uint8_t *key, uint64_t len) {
    @autoreleasepool { [window_manager() setBool:NO forKey:text(key, len)]; }
}

uint32_t spaceman_system_macos(void) { return (uint32_t)NSProcessInfo.processInfo.operatingSystemVersion.majorVersion; }
