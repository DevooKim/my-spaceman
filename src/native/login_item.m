// SMAppService.mainAppService for src/login_item.blood. Every call is a round trip to `smd`.
#import <ServiceManagement/ServiceManagement.h>

int64_t sp_login_item_status(void) {
    @autoreleasepool { return SMAppService.mainAppService.status; }
}

// Registers or unregisters. Answers macOS's words for what went wrong, or NULL.
const void *sp_login_item_set(bool registered) {
    @autoreleasepool {
        SMAppService *service = SMAppService.mainAppService;
        NSError *error = nil;
        BOOL done = registered ? [service registerAndReturnError:&error] : [service unregisterAndReturnError:&error];
        return done ? NULL : CFBridgingRetain(error.localizedDescription ?: @"unknown error");
    }
}

void sp_login_item_open_settings(void) {
    @autoreleasepool { [SMAppService openSystemSettingsLoginItems]; }
}
