// EvTsfDll.cpp — Minimal C++ Windows TSF ITfTextInputProcessorEx bridge calling `vietime_win.h`.
// Build on Windows with MSVC (Win32 SDK 10.0.19041+) linking `adapter_win.dll.lib`, `ole32.lib`, `uuid.lib`.
#include <windows.h>
#include <msctf.h>
#include "../../crates/adapter-win/include/vietime_win.h"

extern "C" {
    static VietImeWinHandle* g_ev_handle = nullptr;

    BOOL WINAPI DllMain(HINSTANCE, DWORD reason, LPVOID) {
        if (reason == DLL_PROCESS_ATTACH) {
            g_ev_handle = vietime_win_new(0, 1); // Telex, Modern
        } else if (reason == DLL_PROCESS_DETACH) {
            if (g_ev_handle != nullptr) {
                vietime_win_free(g_ev_handle);
                g_ev_handle = nullptr;
            }
        }
        return TRUE;
    }
}
