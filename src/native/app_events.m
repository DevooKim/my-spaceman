// What macOS asks the app itself: to end (src/termination.blood) and to open a link
// (src/url_handler.blood). Main thread only.
#import <AppKit/AppKit.h>
#import <ApplicationServices/ApplicationServices.h>
#import <objc/runtime.h>
#include <unistd.h>

static NSString *const g_no_delegate = @"application delegate is unavailable";

static uint32_t (*g_decide)(uint64_t);
static uint64_t g_gate;

static NSApplicationTerminateReply should_terminate(id delegate, SEL selector, NSApplication *application) {
    (void)delegate; (void)selector; (void)application;
    return (NSApplicationTerminateReply)g_decide(g_gate);
}

// `decide(context)` answers every `applicationShouldTerminate:` from now on, in place of the
// delegate's own method: that one, `ui`'s, cancels while a window lives, and would hold up a
// logout Spaceman already agreed to. Answers what went wrong, or NULL.
const void *sp_termination_hook(uint32_t (*decide)(uint64_t), uint64_t context) {
    @autoreleasepool {
        NSApplication *app = NSApplication.sharedApplication;
        id<NSApplicationDelegate> delegate = app.delegate;
        if (!delegate) return CFBridgingRetain(g_no_delegate);
        g_decide = decide;
        g_gate = context;
        class_replaceMethod(object_getClass(delegate), @selector(applicationShouldTerminate:), (IMP)should_terminate, "Q@:@");
        // Refreshes AppKit's cache of which optional methods the delegate has.
        app.delegate = delegate;
        return NULL;
    }
}

// The context of the hook, 0 before there is one.
uint64_t sp_termination_context(void) { return g_gate; }

void sp_termination_reply(bool should_terminate) {
    @autoreleasepool { [NSApplication.sharedApplication replyToApplicationShouldTerminate:should_terminate]; }
}

static void (*g_open)(uint64_t, CFStringRef);
static uint64_t g_links;
// Links that came before there was anyone to open them.
static NSMutableArray<NSString *> *g_waiting;

static void deliver(NSString *link) {
    if (!link) return;
    if (g_open) {
        g_open(g_links, (__bridge CFStringRef)link);
    } else {
        [g_waiting addObject:link];
    }
}

@interface SpacemanLinks : NSObject
@end

@implementation SpacemanLinks
- (void)open:(NSAppleEventDescriptor *)event reply:(NSAppleEventDescriptor *)reply {
    (void)reply;
    @autoreleasepool { deliver([event paramDescriptorForKeyword:keyDirectObject].stringValue); }
}
@end

// Takes the get-URL Apple event, keeping links until `sp_links_open`.
void sp_links_listen(void) {
    @autoreleasepool {
        static SpacemanLinks *links;  // the event manager does not retain it
        if (links) return;
        links = [SpacemanLinks new];
        g_waiting = [NSMutableArray new];
        [NSAppleEventManager.sharedAppleEventManager setEventHandler:links
                                                         andSelector:@selector(open:reply:)
                                                       forEventClass:kInternetEventClass
                                                          andEventID:kAEGetURL];
    }
}

static void open_urls(id delegate, SEL selector, NSApplication *application, NSArray<NSURL *> *urls) {
    (void)delegate; (void)selector; (void)application;
    @autoreleasepool {
        for (NSURL *url in urls) deliver(url.absoluteString);
    }
}

// Hands every link, those that wait first, to `open(context, link)`, and gives the delegate an
// `application:openURLs:`. Answers what went wrong with that method, or NULL.
const void *sp_links_open(void (*open)(uint64_t, CFStringRef), uint64_t context) {
    @autoreleasepool {
        sp_links_listen();
        g_open = open;
        g_links = context;
        for (NSString *link in g_waiting) deliver(link);
        [g_waiting removeAllObjects];

        NSApplication *app = NSApplication.sharedApplication;
        id<NSApplicationDelegate> delegate = app.delegate;
        if (!delegate) return CFBridgingRetain(g_no_delegate);
        SEL selector = @selector(application:openURLs:);
        if ([delegate respondsToSelector:selector])
            return CFBridgingRetain(@"application delegate already implements application:openURLs:");
        if (!class_addMethod(object_getClass(delegate), selector, (IMP)open_urls, "v@:@@"))
            return CFBridgingRetain(@"could not install application URL handler");
        app.delegate = delegate;
        return NULL;
    }
}

// Writes `text` to standard error in one call, whatever becomes of it.
void sp_links_complain(const uint8_t *text, size_t length) { (void)!write(STDERR_FILENO, text, length); }
