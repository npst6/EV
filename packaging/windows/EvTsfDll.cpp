// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>

// EvTsfDll.cpp — Windows TSF ITfTextInputProcessorEx + ITfKeyEventSink COM host for `adapter-win`.
// Compile on Windows with MSVC (Win32 SDK 10.0.19041+) linking `adapter_win.dll.lib`, `ole32.lib`, `uuid.lib`.
#include <windows.h>
#include <msctf.h>
#include <atomic>
#include <cstring>
#include "../../crates/adapter-win/include/vietime_win.h"

class CEvTextService final : public ITfTextInputProcessorEx, public ITfKeyEventSink {
public:
    CEvTextService() : ref_count_(1), client_id_(TF_CLIENTID_NULL), thread_mgr_(nullptr), handle_(vietime_win_new(0, 1)) {}

    ~CEvTextService() {
        if (thread_mgr_ != nullptr) {
            thread_mgr_->Release();
            thread_mgr_ = nullptr;
        }
        if (handle_ != nullptr) {
            vietime_win_free(handle_);
            handle_ = nullptr;
        }
    }

    // IUnknown
    STDMETHODIMP QueryInterface(REFIID riid, void** ppv) override {
        if (!ppv) return E_INVALIDARG;
        *ppv = nullptr;
        if (IsEqualIID(riid, IID_IUnknown) || IsEqualIID(riid, IID_ITfTextInputProcessor) ||
            IsEqualIID(riid, IID_ITfTextInputProcessorEx)) {
            *ppv = static_cast<ITfTextInputProcessorEx*>(this);
        } else if (IsEqualIID(riid, IID_ITfKeyEventSink)) {
            *ppv = static_cast<ITfKeyEventSink*>(this);
        } else {
            return E_NOINTERFACE;
        }
        AddRef();
        return S_OK;
    }

    STDMETHODIMP_(ULONG) AddRef() override { return ++ref_count_; }
    STDMETHODIMP_(ULONG) Release() override {
        ULONG c = --ref_count_;
        if (c == 0) delete this;
        return c;
    }

    // ITfTextInputProcessor / Ex
    STDMETHODIMP Activate(ITfThreadMgr* mgr, TfClientId tid) override {
        return ActivateEx(mgr, tid, 0);
    }

    STDMETHODIMP ActivateEx(ITfThreadMgr* mgr, TfClientId tid, DWORD) override {
        client_id_ = tid;
        if (thread_mgr_ != nullptr) {
            thread_mgr_->Release();
            thread_mgr_ = nullptr;
        }
        if (mgr) {
            thread_mgr_ = mgr;
            thread_mgr_->AddRef();
            ITfKeystrokeMgr* ks = nullptr;
            if (SUCCEEDED(mgr->QueryInterface(IID_ITfKeystrokeMgr, reinterpret_cast<void**>(&ks))) && ks) {
                ks->AdviseKeyEventSink(client_id_, this, TRUE);
                ks->Release();
            }
        }
        return S_OK;
    }

    STDMETHODIMP Deactivate() override {
        if (thread_mgr_ != nullptr && client_id_ != TF_CLIENTID_NULL) {
            ITfKeystrokeMgr* ks = nullptr;
            if (SUCCEEDED(thread_mgr_->QueryInterface(IID_ITfKeystrokeMgr, reinterpret_cast<void**>(&ks))) && ks) {
                ks->UnadviseKeyEventSink(client_id_);
                ks->Release();
            }
            thread_mgr_->Release();
            thread_mgr_ = nullptr;
        }
        client_id_ = TF_CLIENTID_NULL;
        return S_OK;
    }

    // ITfKeyEventSink
    STDMETHODIMP OnSetFocus(BOOL) override {
        if (handle_) {
            HWND fg = GetForegroundWindow();
            vietime_win_focus_changed(handle_, reinterpret_cast<uint64_t>(fg), "tsf-client", "ITfContext", 1);
        }
        return S_OK;
    }

    STDMETHODIMP OnTestKeyDown(ITfContext*, WPARAM wParam, LPARAM, BOOL* pfEaten) override {
        if (!pfEaten) return E_INVALIDARG;
        *pfEaten = (wParam >= 0x20 && wParam <= 0x7E) ? TRUE : FALSE;
        return S_OK;
    }

    STDMETHODIMP OnKeyDown(ITfContext*, WPARAM wParam, LPARAM lParam, BOOL* pfEaten) override {
        if (!pfEaten) return E_INVALIDARG;
        *pfEaten = FALSE;
        if (!handle_) return S_OK;

        uint16_t scan = static_cast<uint16_t>((lParam >> 16) & 0xFF);
        uint8_t mods = ((GetKeyState(VK_SHIFT) & 0x8000) ? 1 : 0) |
                       ((GetKeyState(VK_CONTROL) & 0x8000) ? 2 : 0) |
                       ((GetKeyState(VK_MENU) & 0x8000) ? 4 : 0);
        VietImeWinResult res = vietime_win_handle_key(
            handle_, scan, static_cast<uint16_t>(wParam), static_cast<uint32_t>(wParam), mods, GetTickCount64(), 1, 0);
        if (res.text_utf8 != nullptr) {
            vietime_win_free_string(res.text_utf8);
        }
        *pfEaten = (res.kind != VIETIME_WIN_PASS_THROUGH && res.kind != VIETIME_WIN_UIPI_ELEVATED_PASS_THROUGH) ? TRUE : FALSE;
        return S_OK;
    }

    STDMETHODIMP OnTestKeyUp(ITfContext*, WPARAM, LPARAM, BOOL* pfEaten) override {
        if (pfEaten) *pfEaten = FALSE;
        return S_OK;
    }
    STDMETHODIMP OnKeyUp(ITfContext*, WPARAM, LPARAM, BOOL* pfEaten) override {
        if (pfEaten) *pfEaten = FALSE;
        return S_OK;
    }
    STDMETHODIMP OnPreservedKey(ITfContext*, REFGUID, BOOL* pfEaten) override {
        if (pfEaten) *pfEaten = FALSE;
        return S_OK;
    }

private:
    std::atomic<ULONG> ref_count_;
    TfClientId client_id_;
    ITfThreadMgr* thread_mgr_;
    VietImeWinHandle* handle_;
};
