// Ends the main loop's wait from any thread: a hotkey, a key tap, the worker. The agent's host
// installs the run loop source it answers with; before that, and in the CLI, a wake does nothing.
#include <CoreFoundation/CoreFoundation.h>
#include <stdatomic.h>

static _Atomic(CFRunLoopSourceRef) g_source;

// `source` stays allocated for the rest of the process: another thread may be signalling it.
void spaceman_main_wake_install(CFRunLoopSourceRef source) { atomic_store(&g_source, source); }

void spaceman_main_wake(void) {
    CFRunLoopSourceRef source = atomic_load(&g_source);
    if (!source) return;
    CFRunLoopSourceSignal(source);
    CFRunLoopWakeUp(CFRunLoopGetMain());
}
