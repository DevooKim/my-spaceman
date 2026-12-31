// Constants and callbacks of C frameworks that Blood cannot name itself. Declarations and
// ownership rules: src/macos/sys/*.blood.
#include <ApplicationServices/ApplicationServices.h>
#include <libproc.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <sys/proc_info.h>
#include <sys/wait.h>
#include <unistd.h>

CFBooleanRef sp_boolean(bool value) { return value ? kCFBooleanTrue : kCFBooleanFalse; }

CFStringRef sp_window_key(uint32_t key) {
    const CFStringRef keys[] = {kCGWindowLayer,  kCGWindowNumber, kCGWindowOwnerPID,
                                kCGWindowBounds, kCGWindowAlpha,  kCGWindowOwnerName};
    return keys[key];
}

CFStringRef sp_run_loop_mode(bool common) { return common ? kCFRunLoopCommonModes : kCFRunLoopDefaultMode; }

static void wake(void *info) { (void)info; }

CFRunLoopSourceRef sp_wake_source(void) {
    CFRunLoopSourceContext context = {.perform = wake};
    return CFRunLoopSourceCreate(NULL, 0, &context);
}

extern AXError _AXUIElementGetWindow(AXUIElementRef element, CGWindowID *window) __attribute__((weak_import));

bool sp_has_window_id(void) { return _AXUIElementGetWindow != NULL; }

int32_t sp_window_id(AXUIElementRef element, uint32_t *window) { return _AXUIElementGetWindow(element, window); }

static _Atomic(CFArrayRef) g_attribute_names;

// The attribute names of a batch read, one array for every thread; NULL until it is made.
CFArrayRef sp_attribute_names(void) { return atomic_load(&g_attribute_names); }

// Takes `names` for good, or gives them up when another thread was first. Answers the array kept.
CFArrayRef sp_keep_attribute_names(CFArrayRef names) {
    CFArrayRef kept = NULL;
    if (atomic_compare_exchange_strong(&g_attribute_names, &kept, names)) return names;
    CFRelease(names);
    return kept;
}

uint64_t sp_process_start_ms(int32_t pid) {
    struct proc_bsdinfo info;
    if (pid <= 0 || proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, sizeof info) != (int)sizeof info) return 0;
    return info.pbi_start_tvsec * 1000 + info.pbi_start_tvusec / 1000;
}

uint64_t sp_memory_footprint(void) {
    struct rusage_info_v4 info;
    return proc_pid_rusage(getpid(), RUSAGE_INFO_V4, (rusage_info_t *)&info) == 0 ? info.ri_phys_footprint : 0;
}

void sp_reap(int32_t pid) {
    dispatch_async(dispatch_get_global_queue(QOS_CLASS_BACKGROUND, 0), ^{ waitpid(pid, NULL, 0); });
}
