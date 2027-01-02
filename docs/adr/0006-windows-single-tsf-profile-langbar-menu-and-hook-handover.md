# ADR-0006: Windows dùng 1 bàn phím TSF duy nhất (`buttre Vietnamese`) + full menu trên icon chế độ + bàn giao sạch sang Hook

- **Trạng thái**: Accepted
- **Ngày**: 2026-12-26
- **Thay thế**: [[ADR-0004]] (mỗi kiểu gõ một bàn phím Windows)
- **Liên quan**: [[ADR-0003]]

## Bối cảnh

ADR-0004 đăng ký mỗi kiểu gõ (Telex, VNI, Chữ Nôm và 10+ bàn phím dân tộc `.toml`) thành một
TSF profile riêng trong Windows. Thực địa cho thấy hệ thống bàn phím của Windows hỗ trợ kém
hơn hẳn macOS IMKit và Linux IBus/fcitx5:

1. Thanh tác vụ Windows 11 chỉ hiển thị `ENG`/`VIE`; thêm nhiều profile làm loãng vòng xoay
   `Win+Space` (phải bấm qua nhiều mục thay vì đảo nhanh `US ↔ buttre`).
2. Thêm bàn phím dân tộc/custom `.toml` đòi hỏi quyền Admin (`--register-tsf`) và đi qua nhiều
   tầng Windows Settings; `Ctrl+Shift+1…9` im lặng thất bại nếu profile đó chưa được Add trước.
3. Do `method_owner` chỉ kiểm tra tĩnh xem TSF đã cài chưa (`is_buttre_text_service_enabled()`),
   người dùng cài MSI không mở được bản Hook từ Start Menu khi chuyển sang bàn phím `US` để gõ
   trong ứng dụng không hỗ trợ TSF (game, phần mềm cũ).
4. Trong `OnSetFocus` (`text_service_stub.rs`), `transport_claim::publish` trước đây ghi nhầm
   `GetCurrentThreadId()` thay vì `GetCurrentProcessId()`, làm hỏng khóa chống gõ đôi trong
   Chrome/Telegram khi chạy song song Hook.

## Quyết định

1. **Một bàn phím Windows duy nhất: `buttre Vietnamese`** (`profiles.rs`):
   - Giữ nguyên GUID gốc `{B7447743-7652-4AB6-8D82-250D935EBCC0}` để nâng cấp không mất bàn
     phím người dùng đã thêm.
   - `registration::register_tsf_service` dọn các profile `HKLM` cũ; `keyboard_setup::add_keyboard`
     gọi `InstallLayoutOrTip(..., ILOT_UNINSTALL)` để gỡ sạch các entry `HKCU` cũ (`vni`, `nom`,
     dân tộc…) tránh để lại bàn phím ma trong `Win+Space`.
2. **Icon chế độ TSF (`GUID_LBI_INPUTMODE`, cạnh `ENG`) mang đầy đủ tính năng của tray gốc**:
   - Click trái: bật/tắt nhanh tiếng Việt (`Ctrl+Shift+Space` hoặc ``Ctrl+Shift+` ``).
   - Click phải (`mode_menu.rs`): dựng menu Win32 đầy đủ giống tray bản Hook (`Bật bộ gõ`,
     `Chữ Việt ▸ Telex / VNI`, `Chữ Nôm`, mọi bàn phím dân tộc & custom `.toml`,
     **`Chuyển sang chế độ Hook (app cũ/game)`**, `Cấu hình…`).
   - Đồng bộ kiểu gõ tức thì toàn phiên (mọi tiến trình 32/64-bit, Admin, UWP AppContainer) qua
     TSF Global Compartment `GUID_COMPARTMENT_BUTTRE_METHOD` (`VT_I4` chứa hash FNV-1a 32-bit
     của `method_id`) cạnh `GUID_COMPARTMENT_BUTTRE_ENABLED`, kèm ghi `settings.toml`.
   - Phím tắt thống nhất giữa TSF và Hook: `Ctrl+Shift+Space` (bật/tắt), ``Ctrl+Shift+` `` (tắt),
     `Ctrl+Shift+1…9` và `Ctrl+Shift+F1…F3` (đổi kiểu gõ & bật), `Ctrl+Shift+Z` (đảo từ).
3. **Bàn giao sạch TSF ↔ Hook và tự động thoát hẳn Hook**:
   - Khi chuyển `Win+Space` sang bàn phím khác (như `US`), icon TSF cạnh `ENG` biến mất; mặc
     định `US` là tiếng Anh thuần (phím `WASD` trong game / phím tắt đơn không bị Hook nuốt).
   - Khi cần Hook cho app không hỗ trợ TSF: người dùng có thể bấm **"Chuyển sang chế độ Hook
     (app cũ/game)"** ngay trên menu icon TSF, mở shortcut Start Menu **"buttre - Chế độ Hook"**
     (`buttre.exe --hook`), hoặc đang ở bàn phím `US` rồi mở `buttre.exe`. Cờ `--hook` tự động
     chuyển bàn phím phiên Windows khỏi `buttre Vietnamese` sang layout thường (`US`) ngoài
     call stack COM của TSF.
   - Khi Hook đang chạy mà người dùng bấm `Win+Space` quay lại bàn phím `buttre Vietnamese`,
     `TakeoverTracker` phát hiện TSF hoạt động (`activation_epoch` trong `Local\buttre_tsf_claim_v2`,
     `has_live_claim`, hoặc `is_buttre_profile_active`), lập tức gỡ hook và **thoát hẳn tiến
     trình Hook** — không bao giờ có 2 icon cùng lúc.
   - Sửa `OnSetFocus` ghi đúng PID (`GetCurrentProcessId()`) và mở rộng phía Hook kiểm tra thêm
     PID của `GetGUIThreadInfo(0).hwndFocus` (hỗ trợ cửa sổ con UWP dưới `ApplicationFrameHost.exe`).
4. **Thống nhất đóng gói Windows**:
   - **1 bộ cài MSI duy nhất** (`buttre-<ver>-windows-x86_64.msi`): đăng ký & thêm sẵn duy nhất
     bàn phím `buttre Vietnamese`, kèm shortcut `buttre - Chế độ Hook` và tắt `Ctrl+Shift` đổi
     layout của Windows (tùy chọn).
   - **1 bản Portable ZIP** (`buttre-<ver>-windows-x86_64-hook.zip`): dành cho máy không có
     quyền Admin, chạy thuần Hook + tray.

## Hệ quả

- Bộ cài `product.wxs` bỏ toàn bộ cây 13 feature chọn bàn phím và 13 custom action `--add-keyboard`.
- Người dùng thả file `.toml` mới vào thư mục `keyboards` dùng được ngay ở cả TSF lẫn Hook mà
  không cần Admin / UAC.
- Tên 2 artifact release trên GitHub/SignPath giữ nguyên, không phải thay đổi cấu hình ký số.
