// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 Nguyen Phuc Son Tung <npst66@gmail.com>
// Mô-đun C++ native cho fcitx5 (libenvi.so), gọi chung tiến trình `ev-ime-daemon` qua pipe 100% offline.

#include <fcitx-utils/capabilityflags.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/text.h>

#include <csignal>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

namespace envi {

class DaemonPipe {
public:
    DaemonPipe() = default;
    ~DaemonPipe() { close(); }

    bool ensureRunning() {
        if (pid_ > 0 && in_fp_ && out_fp_) {
            return true;
        }
        close();
        int to_child[2];
        int from_child[2];
        if (pipe(to_child) != 0) {
            return false;
        }
        if (pipe(from_child) != 0) {
            ::close(to_child[0]);
            ::close(to_child[1]);
            return false;
        }
        pid_t pid = fork();
        if (pid < 0) {
            ::close(to_child[0]);
            ::close(to_child[1]);
            ::close(from_child[0]);
            ::close(from_child[1]);
            return false;
        }
        if (pid == 0) {
            dup2(to_child[0], STDIN_FILENO);
            dup2(from_child[1], STDOUT_FILENO);
            ::close(to_child[0]);
            ::close(to_child[1]);
            ::close(from_child[0]);
            ::close(from_child[1]);
            const char *home = std::getenv("HOME");
            if (home && home[0] != '\0') {
                std::string local = std::string(home) + "/.local/bin/ev-ime-daemon";
                execl(local.c_str(), "ev-ime-daemon", static_cast<char *>(nullptr));
            }
            execlp("ev-ime-daemon", "ev-ime-daemon", static_cast<char *>(nullptr));
            _exit(127);
        }
        ::close(to_child[0]);
        ::close(from_child[1]);
        pid_ = pid;
        in_fp_ = fdopen(to_child[1], "w");
        out_fp_ = fdopen(from_child[0], "r");
        if (!in_fp_ || !out_fp_) {
            close();
            return false;
        }
        return true;
    }

    std::string query(const std::string &cmd) {
        if (!ensureRunning()) {
            return "PASS";
        }
        if (std::fprintf(in_fp_, "%s\n", cmd.c_str()) < 0 || std::fflush(in_fp_) != 0) {
            close();
            return "PASS";
        }
        char buf[1024];
        if (!std::fgets(buf, sizeof(buf), out_fp_)) {
            close();
            return "PASS";
        }
        std::string out(buf);
        while (!out.empty() && (out.back() == '\n' || out.back() == '\r')) {
            out.pop_back();
        }
        return out;
    }

    void close() {
        if (in_fp_) {
            std::fputs("QUIT\n", in_fp_);
            std::fflush(in_fp_);
            std::fclose(in_fp_);
            in_fp_ = nullptr;
        }
        if (out_fp_) {
            std::fclose(out_fp_);
            out_fp_ = nullptr;
        }
        if (pid_ > 0) {
            kill(pid_, SIGTERM);
            waitpid(pid_, nullptr, WNOHANG);
            pid_ = -1;
        }
    }

private:
    pid_t pid_ = -1;
    FILE *in_fp_ = nullptr;
    FILE *out_fp_ = nullptr;
};

class EnViEngine final : public fcitx::InputMethodEngineV2 {
public:
    explicit EnViEngine(fcitx::Instance *instance) : instance_(instance) {}

    void activate(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        auto *ic = event.inputContext();
        bool isPassword = ic->capabilityFlags().test(fcitx::CapabilityFlag::Password);
        std::string app = ic->program().empty() ? "fcitx5" : ic->program();
        daemon_.query("FOCUS " + app + (isPassword ? " 1 0" : " 0 0"));
    }

    void reset(const fcitx::InputMethodEntry &, fcitx::InputContextEvent &event) override {
        daemon_.query("RESET");
        event.inputContext()->inputPanel().reset();
        event.inputContext()->updatePreedit();
    }

    void keyEvent(const fcitx::InputMethodEntry &, fcitx::KeyEvent &keyEvent) override {
        if (keyEvent.isRelease()) {
            return;
        }
        auto *ic = keyEvent.inputContext();
        if (ic->capabilityFlags().test(fcitx::CapabilityFlag::Password)) {
            return;
        }
        auto key = keyEvent.key();
        if (key.states().testAny(fcitx::KeyStates{
                fcitx::KeyState::Ctrl, fcitx::KeyState::Alt, fcitx::KeyState::Super})) {
            ic->inputPanel().reset();
            ic->updatePreedit();
            daemon_.query("RESET");
            return;
        }
        std::string resp = "PASS";
        if (key.check(FcitxKey_BackSpace)) {
            resp = daemon_.query("BACKSPACE");
        } else if (key.check(FcitxKey_space)) {
            resp = daemon_.query("SPACE");
        } else if (key.check(FcitxKey_Return) || key.check(FcitxKey_Tab) || key.check(FcitxKey_Escape)
                   || key.check(FcitxKey_Delete) || key.check(FcitxKey_Left) || key.check(FcitxKey_Right)
                   || key.check(FcitxKey_Up) || key.check(FcitxKey_Down) || key.check(FcitxKey_Home)
                   || key.check(FcitxKey_End)) {
            ic->inputPanel().reset();
            ic->updatePreedit();
            daemon_.query("RESET");
            return;
        } else {
            uint32_t chr = fcitx::Key::keySymToUnicode(key.sym());
            if (chr >= 0x20 && chr < 0x7F) {
                std::string cmd = "CHAR ";
                cmd.push_back(static_cast<char>(chr));
                resp = daemon_.query(cmd);
            }
        }
        if (resp.rfind("PREEDIT|", 0) == 0) {
            fcitx::Text preedit;
            preedit.append(resp.substr(8), fcitx::TextFormatFlag::Underline);
            ic->inputPanel().setClientPreedit(preedit);
            ic->updatePreedit();
            keyEvent.filterAndAccept();
        } else if (resp.rfind("COMMIT|", 0) == 0) {
            ic->inputPanel().reset();
            ic->updatePreedit();
            ic->commitString(resp.substr(7));
            keyEvent.filterAndAccept();
        } else if (resp == "HIDE") {
            ic->inputPanel().reset();
            ic->updatePreedit();
            keyEvent.filterAndAccept();
        } else if (resp == "NOOP") {
            keyEvent.filterAndAccept();
        }
    }

private:
    fcitx::Instance *instance_;
    DaemonPipe daemon_;
};

class EnViEngineFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new EnViEngine(manager->instance());
    }
};

} // namespace envi

FCITX_ADDON_FACTORY(envi::EnViEngineFactory);
