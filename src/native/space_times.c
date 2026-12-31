// When macOS last did what src/macos/spaces.blood asks about: noted on the main thread, inside
// callbacks that reach nothing but C, and read by the worker thread.
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <time.h>

// The clock of Blood's std.sys.Clock.now; 0 means never.
static _Atomic uint64_t g_noted[4];
static atomic_bool g_pending;

void sp_note_space_event(uint32_t event) {
    atomic_store_explicit(&g_noted[event], clock_gettime_nsec_np(CLOCK_UPTIME_RAW), memory_order_release);
}

uint64_t sp_space_event_at(uint32_t event) { return atomic_load_explicit(&g_noted[event], memory_order_acquire); }

void sp_set_space_pending(void) { atomic_store_explicit(&g_pending, true, memory_order_release); }

bool sp_take_space_pending(void) { return atomic_exchange_explicit(&g_pending, false, memory_order_acq_rel); }
