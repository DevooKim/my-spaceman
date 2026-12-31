// Focusing one window through SkyLight's private calls, and the pointer's loan to Gemini.
// Declarations: src/macos/apply/single_window.blood and fork_pointer_loan.blood.
#include <dispatch/dispatch.h>
#include <dlfcn.h>
#include <os/lock.h>
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include <sys/sysctl.h>
#include <sys/types.h>

typedef struct { uint32_t high, low; } ProcessSerial;

static int32_t (*g_process_serial)(pid_t, ProcessSerial *);
static int32_t (*g_front_window)(const ProcessSerial *, uint32_t, unsigned long);
static int32_t (*g_post_record)(const ProcessSerial *, uint8_t *);

// Looked up in the loaded images first, then in SkyLight, which stays open so the pointers stay valid.
static void *resolve(const char *name) {
    static void *skylight;
    void *found = dlsym(RTLD_DEFAULT, name);
    if (found) return found;
    if (!skylight) {
        skylight = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_LAZY | RTLD_LOCAL);
        if (!skylight) return NULL;
    }
    return dlsym(skylight, name);
}

// Whether all three calls exist. The others here may be made only once this has said yes.
bool sp_front_switch_resolve(void) {
    static dispatch_once_t once;
    static bool found;
    dispatch_once(&once, ^{
        found = (g_process_serial = resolve("GetProcessForPID"))
            && (g_front_window = resolve("_SLPSSetFrontProcessWithOptions"))
            && (g_post_record = resolve("SLPSPostEventRecordTo"));
    });
    return found;
}

int32_t sp_process_serial(int32_t pid, ProcessSerial *serial) { return g_process_serial(pid, serial); }

int32_t sp_front_window(const ProcessSerial *serial, uint32_t window, uint64_t options) {
    return g_front_window(serial, window, options);
}

int32_t sp_post_event_record(const ProcessSerial *serial, uint8_t *record) { return g_post_record(serial, record); }

// Fills `buffer` with this macOS's version and returns its length, 0 when it cannot be read.
size_t sp_product_version(uint8_t *buffer, size_t capacity) {
    size_t length = capacity;
    if (sysctlbyname("kern.osproductversion", buffer, &length, NULL, 0) != 0) return 0;
    return strnlen((const char *)buffer, length);
}

typedef struct { int32_t from_x, from_y, to_x, to_y; bool lent; } PointerLoan;

static os_unfair_lock g_loan_lock = OS_UNFAIR_LOCK_INIT;
static PointerLoan g_loan;

// The one loan of the process: any thread may ask where the user left the pointer.
void sp_pointer_loan_lock(PointerLoan *loan) {
    os_unfair_lock_lock(&g_loan_lock);
    *loan = g_loan;
}

void sp_pointer_loan_unlock(const PointerLoan *loan) {
    g_loan = *loan;
    os_unfair_lock_unlock(&g_loan_lock);
}

// Calls `callback(context)` once on a background thread, `ns` from now.
void sp_after(uint64_t ns, void (*callback)(uint64_t), uint64_t context) {
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)ns), dispatch_get_global_queue(QOS_CLASS_USER_INITIATED, 0),
                   ^{ callback(context); });
}
