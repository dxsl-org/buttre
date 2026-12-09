/* fcitx5-buttre — the C++ shim between fcitx5's in-process engine API and
 * buttre's Rust core (buttre_ffi.h). Kept deliberately thin: ALL composition
 * semantics live behind bt_engine_process_keysym (the same EngineBridge the
 * IBus and Wayland paths use), so the three Linux paths cannot drift.
 *
 * Tri-surface sync — BOTH directions:
 *  - read: the shared method file (~/.config/buttre/method) is re-checked
 *    (one stat) per key event and on activate, mirroring the IBus engine's
 *    per-keystroke generation check — a switch made in the tray or config
 *    window applies on the next keystroke and re-checks the panel menu.
 *  - write: picking a method from this addon's status-area menu writes the
 *    same file (atomic temp+rename, mirroring method_sync::write_method_to)
 *    so the tray and config window follow, exactly like an IBus-panel radio
 *    click.
 */

#include <fcitx-utils/misc.h>
#include <fcitx/action.h>
#include <fcitx/addonfactory.h>
#include <fcitx/addoninstance.h>
#include <fcitx/addonmanager.h>
#include <fcitx/candidatelist.h>
#include <fcitx/inputcontext.h>
#include <fcitx/inputmethodengine.h>
#include <fcitx/inputpanel.h>
#include <fcitx/instance.h>
#include <fcitx/statusarea.h>
#include <fcitx/userinterfacemanager.h>

#include <buttre_ffi.h>

#include <array>
#include <cstdlib>
#include <filesystem>
#include <fstream>
#include <memory>
#include <string>

namespace {

/* The four built-in methods, in tray-menu order. Custom keyboard TOMLs are
 * accepted through the shared file (read side) but not listed here yet. */
struct MethodEntry {
    const char *id;
    const char *label;
    const char *icon; /* icon-theme name; PNGs installed by this addon's CMake */
};
constexpr std::array<MethodEntry, 4> kMethods{{
    {"english", "English", "buttre-english"},
    {"telex", "Telex", "buttre-telex"},
    {"vni", "VNI", "buttre-vni"},
    {"nom", "Chữ Nôm", "buttre-nom"},
}};

/* Candidate page size — matches ibus_props::LOOKUP_PAGE_SIZE so digit keys
 * and paging behave identically on both panels. */
constexpr uint32_t kPageSize = 9;

/* ~/.config/buttre/method (XDG_CONFIG_HOME honored, like dirs::config_dir). */
std::filesystem::path sharedMethodPath() {
    if (const char *xdg = std::getenv("XDG_CONFIG_HOME"); xdg && *xdg) {
        return std::filesystem::path(xdg) / "buttre/method";
    }
    if (const char *home = std::getenv("HOME"); home && *home) {
        return std::filesystem::path(home) / ".config/buttre/method";
    }
    return {};
}

std::string readTrimmed(const std::filesystem::path &path) {
    std::ifstream in(path);
    std::string content((std::istreambuf_iterator<char>(in)),
                        std::istreambuf_iterator<char>());
    const auto last = content.find_last_not_of(" \t\r\n");
    return last == std::string::npos ? std::string() : content.substr(0, last + 1);
}

/* Atomic write, mirroring the Rust side (method_sync::write_method_to):
 * temp file + rename in the same directory so no reader sees a torn file. */
bool writeSharedMethod(const std::string &method) {
    const auto path = sharedMethodPath();
    if (path.empty()) {
        return false;
    }
    std::error_code ec;
    std::filesystem::create_directories(path.parent_path(), ec);
    if (ec) {
        return false;
    }
    const auto tmp = path.parent_path() / ".method.tmp";
    {
        std::ofstream out(tmp, std::ios::trunc);
        if (!out) {
            return false;
        }
        out << method;
    }
    std::filesystem::rename(tmp, path, ec);
    return !ec;
}

} // namespace

class ButtreEngine final : public fcitx::InputMethodEngineV2 {
public:
    explicit ButtreEngine(fcitx::Instance *instance) : instance_(instance) {
        engine_ = bt_engine_new(nullptr);
        setupActions();
        refreshMethodFromSharedFile(nullptr);
    }

    ~ButtreEngine() override { bt_engine_free(engine_); }

    void keyEvent(const fcitx::InputMethodEntry & /*entry*/,
                  fcitx::KeyEvent &keyEvent) override {
        /* X keycode of the right Alt key (evdev KEY_RIGHTALT 100 + 8). Held =
         * AltGr, whether the OS layout maps it to Alt_R or ISO_Level3_Shift;
         * tracked from its own press/release since the modifier state cannot
         * tell it from the left Alt. */
        constexpr int kRightAltKeycode = 108;
        if (keyEvent.rawKey().code() == kRightAltKeycode) {
            rightAltHeld_ = !keyEvent.isRelease();
        }
        if (keyEvent.isRelease() || engine_ == 0) {
            return;
        }
        auto *ic = keyEvent.inputContext();
        refreshMethodFromSharedFile(ic);
        /* AltGr layer (Khmer NiDA levels 3/4), resolved by the engine from
         * the physical key. No glyph there → fall through to the ordinary
         * Alt-combo handling below. */
        const fcitx::KeyStates noAltGr{fcitx::KeyState::Ctrl, fcitx::KeyState::Super};
        if (rightAltHeld_ && !keyEvent.rawKey().states().testAny(noAltGr) &&
            keyEvent.rawKey().code() > 8) {
            const BtKeyResult altgr = bt_engine_process_altgr(
                engine_, static_cast<uint32_t>(keyEvent.rawKey().code() - 8),
                keyEvent.rawKey().states().test(fcitx::KeyState::Shift));
            if (altgr.handled) {
                applyResult(ic, altgr);
                keyEvent.filterAndAccept();
                return;
            }
        }
        /* Ctrl/Alt/Super combos (copy, paste, save, window shortcuts) carry
         * no modifier info through bt_engine_process_keysym (keysym-only
         * ABI), so process_keysym would compose the bare letter and this
         * addon would swallow every shortcut. Commit whatever is pending —
         * same rule the ibus/wayland backends apply
         * (ibus.rs::is_control_combo) — then let the combo reach the
         * client untouched.
         *
         * BEFORE the candidate routing below, not after: with a Nôm list
         * open, Ctrl+Space's keysym IS space, so the router would read it as
         * "select the highlighted candidate" and eat the shortcut. Same
         * ordering the Windows text service uses (`should_ignore` ahead of
         * `handle_candidate_key`). */
        /* Built from the three plain flags, not the Ctrl_Alt_Super alias:
         * the alias is not present in every fcitx5 5.x header line, and the
         * addon must compile against whatever libfcitx5core-dev the distro
         * ships. */
        const fcitx::KeyStates comboMask{fcitx::KeyState::Ctrl, fcitx::KeyState::Alt,
                                         fcitx::KeyState::Super};
        if (keyEvent.rawKey().states().testAny(comboMask)) {
            applyResult(ic, bt_engine_flush(engine_));
            return;
        }
        const auto sym = static_cast<uint32_t>(keyEvent.rawKey().sym());
        /* Candidate navigation next (mirror of ibus.rs): while the Nôm
         * list is showing, digits/arrows/paging/Return-Space drive the
         * BRIDGE's cursor instead of composing — otherwise digit keys
         * would type into the word and PgUp/PgDn would flush it.
         * Next-word suggestions (shown after a committed candidate, no
         * preedit) leave Return to process_keysym — it ends them and
         * reaches the client — and take Escape as "dismiss". */
        if (bt_engine_candidate_count(engine_) > 0) {
            const bool suggesting = bt_engine_suggesting(engine_);
            bool routed = true;
            BtKeyResult navResult;
            switch (sym) {
            case 0xFF1B /*Escape*/:
                if (!suggesting) {
                    routed = false;
                    break;
                }
                bt_engine_reset(engine_);
                clearPanel(ic);
                keyEvent.filterAndAccept();
                return;
            case 0xFF0D /*Return*/:
                if (suggesting) {
                    routed = false;
                    break;
                }
                navResult = bt_engine_select_current(engine_);
                break;
            case 0x0020 /*space*/:
                navResult = bt_engine_select_current(engine_);
                break;
            case 0xFF54 /*Down*/:
            case 0xFF53 /*Right*/:
                navResult = bt_engine_cursor_next(engine_);
                break;
            case 0xFF52 /*Up*/:
            case 0xFF51 /*Left*/:
                navResult = bt_engine_cursor_prev(engine_);
                break;
            case 0xFF56 /*Page_Down*/:
                navResult = bt_engine_cursor_page_down(engine_, kPageSize);
                break;
            case 0xFF55 /*Page_Up*/:
                navResult = bt_engine_cursor_page_up(engine_, kPageSize);
                break;
            default:
                if (sym >= '1' && sym <= '9') {
                    navResult = bt_engine_select_at_page(engine_, sym - '1', kPageSize);
                } else {
                    routed = false;
                }
            }
            if (routed) {
                applyResult(ic, navResult);
                keyEvent.filterAndAccept();
                return;
            }
        }
        const BtKeyResult result = bt_engine_process_keysym(engine_, sym);
        applyResult(ic, result);
        if (result.handled) {
            keyEvent.filterAndAccept();
        }
        /* handled == false with a commit set is the break-key contract:
         * the word was committed above and the original key still reaches
         * the client because we did NOT filter the event. */
    }

    void activate(const fcitx::InputMethodEntry & /*entry*/,
                  fcitx::InputContextEvent &event) override {
        auto *ic = event.inputContext();
        refreshMethodFromSharedFile(ic);
        /* One engine_ handle serves every input context (fcitx5 creates one
         * engine instance per addon, not per IC) — without this, a
         * composition left pending when a window closed without
         * deactivate() (or reset() not delivered) would leak into the next
         * focused window's first keystroke. */
        bt_engine_reset(engine_);
        /* (Re)attach the panel entries for this input context — the status
         * area is per-IC and cleared when the input method changes. The
         * method actions sit FLAT at the top level (checked = current),
         * matching the IBus panel's radio layout. */
        auto &statusArea = ic->statusArea();
        for (auto &action : methodActions_) {
            statusArea.addAction(fcitx::StatusGroup::InputMethod, action.get());
        }
        statusArea.addAction(fcitx::StatusGroup::InputMethod, &configAction_);
    }

    /* Focus is leaving: commit the pending word (never drop typed text). */
    void deactivate(const fcitx::InputMethodEntry & /*entry*/,
                    fcitx::InputContextEvent &event) override {
        if (engine_ == 0) {
            return;
        }
        applyResult(event.inputContext(), bt_engine_flush(engine_));
    }

    /* Hard reset (IC reset): discard, no commit. */
    void reset(const fcitx::InputMethodEntry & /*entry*/,
               fcitx::InputContextEvent &event) override {
        if (engine_ == 0) {
            return;
        }
        bt_engine_reset(engine_);
        clearPanel(event.inputContext());
    }

    /* Candidate click/selection → committed value + fresh panel state. */
    void selectCandidate(fcitx::InputContext *ic, uint32_t index) {
        applyResult(ic, bt_engine_select_candidate(engine_, index));
    }

private:
    class ButtreCandidateWord final : public fcitx::CandidateWord {
    public:
        ButtreCandidateWord(ButtreEngine *engine, uint32_t index, fcitx::Text text)
            : fcitx::CandidateWord(std::move(text)), engine_(engine), index_(index) {}
        void select(fcitx::InputContext *ic) const override {
            engine_->selectCandidate(ic, index_);
        }

    private:
        ButtreEngine *engine_;
        uint32_t index_;
    };

    /* Build the status-area UI once: one checkable action per built-in
     * method, added FLAT to the status area on activate (fcitx has no radio
     * group primitive — checked state is maintained by hand in
     * syncActionStates), plus a "Cấu hình…" launcher. */
    void setupActions() {
        auto &ui = instance_->userInterfaceManager();
        for (const auto &entry : kMethods) {
            auto action = std::make_unique<fcitx::SimpleAction>();
            action->setShortText(entry.label);
            action->setIcon(entry.icon);
            action->setCheckable(true);
            const std::string id = entry.id;
            connections_.emplace_back(action->connect<fcitx::SimpleAction::Activated>(
                [this, id](fcitx::InputContext *ic) { switchMethod(id, ic); }));
            ui.registerAction(std::string("buttre-method-") + entry.id, action.get());
            methodActions_.push_back(std::move(action));
        }
        configAction_.setShortText("Cấu hình…");
        configAction_.setIcon("configure");
        configAction_.setLongText("Mở cửa sổ cấu hình buttre");
        connections_.emplace_back(configAction_.connect<fcitx::SimpleAction::Activated>(
            [](fcitx::InputContext * /*ic*/) {
                fcitx::startProcess({"buttre", "--config"});
            }));
        ui.registerAction("buttre-config", &configAction_);
    }

    /* Panel-menu click: switch the engine AND persist to the shared file so
     * the tray and config window follow (the write half of tri-surface). */
    void switchMethod(const std::string &id, fcitx::InputContext *ic) {
        if (id == method_ || !bt_engine_set_method(engine_, id.c_str())) {
            return;
        }
        method_ = id;
        if (writeSharedMethod(id)) {
            /* Remember the mtime WE created so the per-keystroke check does
             * not immediately re-read our own write (echo suppression). */
            std::error_code ec;
            const auto mtime = std::filesystem::last_write_time(sharedMethodPath(), ec);
            if (!ec) {
                methodMtime_ = mtime;
            }
        }
        syncActionStates(ic);
        clearPanel(ic); /* a method switch resets any live composition */
    }

    /* Map one ABI result onto the input context. Order is the bridge's
     * contract: commit FIRST (the committed word must land before any
     * preedit/panel change), then preedit, then candidates. */
    void applyResult(fcitx::InputContext *ic, const BtKeyResult &result) {
        if (ic == nullptr) {
            return;
        }
        if (result.commit != nullptr && *result.commit != '\0') {
            ic->commitString(result.commit);
        }
        const std::string preedit = result.preedit ? result.preedit : "";
        fcitx::Text text(preedit, fcitx::TextFormatFlag::Underline);
        text.setCursor(static_cast<int>(preedit.size()));
        if (ic->capabilityFlags().test(fcitx::CapabilityFlag::Preedit)) {
            ic->inputPanel().setClientPreedit(text);
        } else {
            ic->inputPanel().setPreedit(text);
        }
        updateCandidates(ic);
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

    void updateCandidates(fcitx::InputContext *ic) {
        const uint32_t count = bt_engine_candidate_count(engine_);
        if (count == 0) {
            ic->inputPanel().setCandidateList(nullptr);
            return;
        }
        auto list = std::make_unique<fcitx::CommonCandidateList>();
        list->setPageSize(static_cast<int>(kPageSize));
        for (uint32_t i = 0; i < count; ++i) {
            const char *display = bt_engine_candidate_display(engine_, i);
            if (display == nullptr) {
                break; /* list changed under us — stop at the ABI's edge */
            }
            list->append<ButtreCandidateWord>(this, i, fcitx::Text(display));
        }
        /* The bridge owns the cursor; render its highlight (this also puts
         * the visible page where the cursor is). */
        list->setGlobalCursorIndex(
            static_cast<int>(bt_engine_candidate_cursor(engine_)));
        ic->inputPanel().setCandidateList(std::move(list));
    }

    void clearPanel(fcitx::InputContext *ic) {
        if (ic == nullptr) {
            return;
        }
        ic->inputPanel().reset();
        ic->updatePreedit();
        ic->updateUserInterface(fcitx::UserInterfaceComponent::InputPanel);
    }

    /* Push method_ into the panel UI: exactly one method action is checked.
     * `ic` non-null → repaint that context's panel. */
    void syncActionStates(fcitx::InputContext *ic) {
        for (size_t i = 0; i < methodActions_.size(); ++i) {
            methodActions_[i]->setChecked(method_ == kMethods[i].id);
        }
        if (ic != nullptr) {
            for (auto &action : methodActions_) {
                action->update(ic);
            }
        }
    }

    /* One stat per call; reload only on mtime change. Unknown/empty file
     * falls back to telex — same normalization the Rust reader applies. */
    void refreshMethodFromSharedFile(fcitx::InputContext *ic) {
        const auto path = sharedMethodPath();
        if (path.empty()) {
            return;
        }
        std::error_code ec;
        const auto mtime = std::filesystem::last_write_time(path, ec);
        if (!ec && mtime == methodMtime_) {
            return;
        }
        if (!ec) {
            methodMtime_ = mtime;
        }
        std::string method = readTrimmed(path);
        if (method.empty()) {
            method = "telex";
        }
        if (method != method_ && bt_engine_set_method(engine_, method.c_str())) {
            method_ = method;
        }
        syncActionStates(ic);
    }

    fcitx::Instance *instance_;
    uint64_t engine_ = 0;
    bool rightAltHeld_ = false;
    std::string method_ = "telex";
    std::filesystem::file_time_type methodMtime_{};

    fcitx::SimpleAction configAction_;
    std::vector<std::unique_ptr<fcitx::SimpleAction>> methodActions_;
    std::vector<fcitx::ScopedConnection> connections_;
};

class ButtreEngineFactory final : public fcitx::AddonFactory {
public:
    fcitx::AddonInstance *create(fcitx::AddonManager *manager) override {
        return new ButtreEngine(manager->instance());
    }
};

FCITX_ADDON_FACTORY(ButtreEngineFactory)
