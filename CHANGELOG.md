# Nhật Ký Thay Đổi

Tất cả thay đổi đáng chú ý của buttre được ghi lại tại đây. Định dạng theo [Keep a Changelog](https://keepachangelog.com); phiên bản theo SemVer.

## [Unreleased]

## [0.9.18-beta] — 2027-01-02

- Gõ tắt (Linux & Windows): bật mặc định `Settings::shorthand = true` cho bản cài mới (không ảnh hưởng gõ thường khi `macros.toml` trống; đặt `shorthand = false` vẫn tắt toàn cục).
- Cửa sổ Cấu hình (`buttre --config`): thêm công tắc `"Bật chức năng gõ tắt"` cùng nút `"Mở tệp gốc"` ngay trên tab **"Gõ tắt"**, làm mờ danh sách khi tắt tổng và tự bật `shorthand` khi người dùng thêm/lưu một mục gõ tắt đang bật.
- Linux (`fcitx5-buttre` / `buttre-ffi`): nối `HostSync` (`macro_sync`, `strict_spelling`, `raw_backspace`, `learning_sync`) vào C ABI để gõ tắt, kiểm tra chính tả chặt, chế độ xóa phím thô và từ học cá nhân hoạt động đầy đủ kèm tự nạp lại trực tiếp trên fcitx5.
- Linux (IBus, Wayland-native) & macOS: ở chế độ **"Gõ thẳng không gạch chân"** (`use_preedit = false`), nhấn `Enter` sau từ gõ tắt giờ bung từ tại chỗ, nhường phím `Return` cho ứng dụng và xóa sạch bộ đệm dòng.

## [0.9.17-beta] — 2027-01-02

- Windows: gộp các kiểu gõ vào một bàn phím `buttre Vietnamese`. Chọn Telex, VNI, chữ Nôm hoặc kiểu gõ tùy chỉnh từ biểu tượng TSF trên thanh tác vụ.
- Windows: khi chọn “Chuyển sang chế độ Hook”, chỉ mở khay Hook sau khi xác nhận bàn phím US ở cửa sổ đang dùng. Hook tự thoát khi quay lại TSF bằng `Win+Space`.
- Windows: dùng một bộ cài MSI cho TSF và Hook, giữ bản ZIP di động chỉ dùng Hook.
- Chữ Nôm: bổ sung dữ liệu chữ Hán–Nôm hiếm từ các nguồn mã nguồn mở và tài liệu hóa nguồn từ điển.
- Mới: bộ gõ tiếng **Raglay (Khánh Hòa)** (`keyboards/raglay.toml`) theo tài liệu *Vungã Sanãq Raglai* — 7 nguyên âm (`a e i o ơ u ư`), 3 dấu đặc biệt đặt liền sau nguyên âm (`f`/`` ` `` huyền, `x`/`~` ngã, `z` hỏi), giữ nguyên `r s j w` và dấu `?` cuối câu.
- Linux (Wayland-native: niri, COSMIC, sway, Hyprland): mở ứng dụng `buttre` hoặc `buttre --autostart` tự khởi chạy và quản lý tiến trình `buttre --ime` cùng biểu tượng trạng thái (StatusNotifierItem); bấm **Thoát** hoặc mở `fcitx5`/`IBus` tự dừng `--ime` và nhả Wayland input-method seat.
- Cửa sổ Cấu hình (`buttre --config`): nâng Lipos lên `0.5.4` từ crates.io (sửa nhập liệu tab, window grabs và điều hướng phím Tab trên Linux X11/Wayland).

## [0.9.16-beta] — 2026-12-25

- Chữ Nôm: làm sạch toàn diện cơ sở dữ liệu `buttre_nom.db` (99.940 mục) — loại bỏ trọng số Rime, ký hiệu chú thích (`※𡨸翻音`, `；`, `⇔`, `ⓗ`) và dấu câu toàn chiều rộng dính vào chữ/nghĩa trên hơn 4.500 từ ghép; sửa quy tắc đặt dấu thanh tiếng Việt cho `qu-`/`gi-` và vần đóng `oa`/`oe`/`uy` (khắc phục 499 từ ghép như `tác giả`, `điện thoại`, `kết quả`, `giáo dục`, `hoàng đế` và hơn 180 chữ đơn như `過` quá, `者` giả, `果` quả, `外` ngoài, `解` giải); chuẩn hóa toàn bộ dữ liệu sang Unicode NFC (khôi phục tra cứu viết liền không dấu cho 209 từ Hán-Việt như `aihong` → 哀鴻 và hợp nhất 40 chữ CJK Compatibility trùng lặp); loại các mục hỏng từ nguồn (`𡄰z`, `談文話`, `遺文產`, `市場長`…), sửa 7.945 bản ghi JSON metadata không hợp lệ, phân loại đúng chữ đơn có dấu đọc `𖿱` (`女𖿱` nữa) và sửa cú pháp trigger FTS5 external-content
- Windows (TSF): thêm lời nhắc ở màn hình hoàn tất bộ cài MSI, ghi chú phát hành và tài liệu hướng dẫn người dùng khởi động lại ứng dụng đang mở cùng Windows Explorer (hoặc khởi động lại máy) sau khi cài/nâng cấp để nạp DLL mới

## [0.9.15-beta] — 2026-12-21

- windows (TSF): tạo thư mục mới hoặc đổi tên file trong File Explorer vẫn mất chữ đang gạch chân khi nhấn Enter/Tab hoặc click chuột ở bản 0.9.14-beta — ô nhập `Edit` của Explorer nằm trong control con của view (`DirectUIHWND`/`SysListView32`) nên trước đây không được bật cờ tự chốt chữ khi mất focus. Giờ bộ gõ dò cả các control con nên chữ đang gõ được giữ lại

## [0.9.14-beta] — 2026-12-21

- windows (TSF): sửa mất chữ đang gạch chân khi tạo hoặc đổi tên file/thư mục trong File Explorer, Desktop và hộp thoại Open/Save Win32 — trên ô nhập `Edit` chạy qua lớp tương thích CUAS/IMM32, nhấn Enter/Tab trước đây kết thúc ô nhập trước khi chuỗi vừa chốt kịp đến control, còn click chuột ra ngoài bị control tự hủy vùng gõ dở. Giờ Enter/Tab trên context tạm chốt chữ đồng bộ rồi mới phát lại phím, và ô `Edit` được bật cờ tự chốt khi mất focus (kèm gõ tắt/sửa cuối từ và thu thập từ học)
- cửa sổ Cấu hình (`buttre --config`): chuyển từ Slint sang Lipos — vẽ bằng CPU trên mọi hệ điều hành (không cần GPU hay Qt), chữ và dấu tick nét theo DPI, bỏ toàn bộ cây phụ thuộc Slint
- Windows: bản phát hành ký số qua SignPath Foundation khi kho đã cấu hình (MSI ký sâu cả `buttre.exe` và hai DLL bên trong, ZIP Hook ký `buttre.exe`); exe và DLL mang thông tin phiên bản (Properties → Details). Xem [docs/CODE_SIGNING.md](docs/CODE_SIGNING.md)
- Mọi bản phát hành có `SHA256SUMS` và chứng thực nguồn gốc build của GitHub cho từng file (`gh attestation verify`)

## [0.9.13-beta] — 2026-12-10

- Khmer: thêm lớp AltGr và Shift+AltGr theo chuẩn NiDA (ឝ ឞ ឯ ឱ ៖ ៈ, chữ số Lek Attak, ký hiệu âm lịch); trên macOS phím Option thay AltGr
- Chữ Nôm: gõ "của" có thể chèn thêm một ký tự vô hình (BOM) trước 𧵑 và 𧵑 bị xếp hạng thấp — đã sửa từ điển
- Tây Nguyên: gõ theo bàn phím Dega mà người Êđê, Jrai, Bahnar, Koho, Mnông đang dùng — dấu trăng chuyển sang phím `x` (`ax` ă, `ex` ĕ, `ix` ĭ, `ox` ŏ, `ux` ŭ, `yx` y̆, `aax` â̆, `eex` ê̆, `oox` ô̆, `owx` ơ̆, `uux` ư̆), thêm `uu` ư, `i^` î, `u^` û và dấu huyền bằng phím `` ` `` (`` a` `` à, `` ee` `` ề…). Phím `v` không còn là dấu trăng
- Mới: bộ gõ chữ Hmông Việt (chữ 1961 theo Nghị định 206-CP, đang dạy trong trường phổ thông) — chữ cái như Quốc ngữ (`aa` â, `ow` ơ, `uw` ư, `dd` đ…), thanh điệu là chữ cái cuối k/l/s/r/v/x/z nên không bị nuốt
- Chữ Nôm: từ điển gộp thêm dữ liệu Nôm Na Việt (rime-nom-viet, MIT) — từ 46 nghìn lên 100 nghìn mục, có chữ mới ở khối Unicode Ext H/J, dấu đọc cá/nháy; gõ liền không dấu cả cụm từ (`vietnam` → 越南, `quocngu` → 國語); bổ sung cách đọc cho 17 nghìn mục cũ, sửa nghĩa thiếu dấu ("an com" → "ăn cơm")
- Mới: bộ gõ La Hủ (Lahu) theo bàn phím Lahu của Keyman — chữ Latinh, dấu thanh ˬ ˍ ꞈ (`;` `/` `[`) và ˇ ˉ ˆ (Shift), dấu câu bị chiếm chỗ gõ bằng `\`, Shift+\ và AltGr
- Chữ Nôm: gợi ý chữ tiếp theo ngay sau khi chọn một chữ (theo từ ghép trong từ điển, xếp theo tần suất; 1–9/Space chọn, Esc tắt, gõ phím khác thì tự tắt) trên mọi nền tảng
- Tùy chọn cài phông chữ Nôm (Nom Na Tong — MIT, Jigmo — CC0) khi cài: nhóm tính năng trong MSI, mục Customize trong pkg macOS, gói riêng `buttre-fonts-*` cho deb/rpm

## [0.9.12-beta] — 2026-12-09

- bộ gõ dân tộc: Hmông gõ mất chữ (`hma` ra `ha`, `pla` ra `pa`) — đã sửa, mọi chữ RPA giữ nguyên
- bộ gõ dân tộc (Tây Nguyên, Mường/Tày/Nùng, Thái Latinh, Chăm Latinh): âm tiết không phải tiếng Việt không còn bị trả về phím thô (`ewdeh` ra `ĕdeh`, `ddak` ra `đak`); dấu chỉ ăn khi gõ liền sau chữ nó sửa (`ana` giữ nguyên)
- Tây Nguyên: bỏ thanh điệu (s/f/r/x/j là chữ cái, `Bahnar` giữ nguyên); thêm ƀ č ñ (`bb` `cc` `nn`) và dấu trăng phím `v`: ĕ ĭ ŏ ŭ (`ev` `iv` `ov` `uv`), ê̆ ô̆ ơ̆ ư̆ (`eev` `oov` `owv` `uwv`)
- Khmer: phím Shift hoạt động (phụ âm nhóm 2 គ ទ ព…, dấu ី ូ ែ…); bố cục sửa đúng chuẩn NiDA, thêm chữ số Khmer và ៊ ។ ៗ ៛ ឥ ឲ; từ dài hơn 16 phím không còn ra chữ Latin
- Chăm Akhar Thrah: theo chuẩn Chamkey (cặp âm mũi m/M, n/N…, phụ âm cuối gõ đúp, dấu nguyên âm Shift+số), sửa các ký tự sai mã Unicode, thêm dấu nguyên âm, phụ âm giữa và dấu câu Chăm
- Chăm Latinh: `ny` ra ñ; thêm ĕ ĭ ŏ ŭ
- Mới: bộ gõ chữ Thái Việt (Tai Viet) theo bố cục Tai Dam của SIL — chữ thường là phụ âm thấp, Shift là phụ âm cao

## [0.9.11-beta] — 2026-12-09

- linux (IBus, fcitx5, Wayland-native): gõ dở một từ rồi nhấn Ctrl (hoặc Alt, Super) thì chữ đang gõ biến mất, phải nhấn thêm phím khác mới chèn vào — phím Ctrl nhấn riêng được chuyển thẳng cho app trong khi bộ gõ vẫn giữ từ, app xoá phần chữ đang gõ dở. Giờ nhấn Ctrl/Alt/Super là chèn ngay từ đang gõ rồi mới chuyển phím cho app (Ctrl+C, Ctrl+V… vẫn chạy như cũ); Shift, Caps Lock, AltGr không đổi

## [0.9.10-beta] — 2026-12-03

- windows (TSF): gõ trong thanh địa chỉ và form của Chrome đôi khi hiện lại cả loạt chữ trước đó hoặc từ vừa xoá — Chrome đóng chữ đang gõ dở mà không báo cho bộ gõ, nên phím sau ghi lại nguyên từ cũ đè lên văn bản trước con trỏ dù người dùng đã xoá bằng Backspace hay click sang chỗ khác. Giờ trước mỗi phím bộ gõ đọc lại văn bản ngay trước con trỏ và chỉ gõ tiếp từ cũ khi nó còn nguyên

## [0.9.9-beta] — 2026-11-24

- linux (Wayland-native, gõ thẳng): phím BackSpace dùng để sửa dấu lấy theo keymap hiện tại thay vì cố định keycode 14 — khi compositor chuyển cho bộ gõ keymap của một bàn phím ảo (`wtype`, điều khiển từ xa), keycode 14 có thể là chữ khác và sửa dấu gõ ra rác

## [0.9.8-beta] — 2026-11-24

- linux (Wayland-native: sway, Hyprland, labwc, niri, COSMIC): "Gõ thẳng không gạch chân" giờ chạy trên giao thức này (trước chỉ IBus và KDE) — cần cho app COSMIC (cosmic-edit, cosmic-term) vì chúng không vẽ chữ đang gõ dở, chữ chỉ hiện khi bấm Space. Sửa dấu bằng `delete_surrounding_text` khi ô nhập báo nội dung, còn lại (app COSMIC, terminal) gửi BackSpace qua bàn phím ảo. Đã kiểm cosmic-edit, cosmic-term, ô nhập GTK trên COSMIC

## [0.9.7-beta] — 2026-11-24

- linux (Wayland-native: sway, Hyprland, labwc, niri, COSMIC): kiểu gõ Nôm có cửa sổ danh sách chữ ngay dưới con trỏ — popup `zwp_input_popup_surface_v2` của giao thức input method, cách fcitx5 làm trên các compositor này; không cần extension. Trước đây chỉ chọn "mù" bằng Space/1–9. Đã kiểm sway 1.10, Hyprland 0.57, labwc, niri 26.04 (lồng), COSMIC (Pop!_OS 24.04)
- linux (Wayland-native, KDE): cửa sổ danh sách chữ Nôm vẽ theo scale lớn nhất của màn hình (`wl_output.scale`) — nét trên màn HiDPI thay vì bị phóng mờ; ở Hyprland scale 2 bản 1× to gấp đôi và bị đẩy ra ngoài màn hình

## [0.9.6-beta] — 2026-11-24

- linux: tray crash ngay khi khởi động (SIGSEGV) trên compositor Wayland không có Xwayland — vd. niri chưa cài `xwayland-satellite`. Thư viện phím tắt toàn cục chỉ có backend X11 và đọc display rỗng; trước đây chỉ chặn khi thiếu cả `DISPLAY` lẫn `WAYLAND_DISPLAY`. Giờ thiếu `DISPLAY` là tray chạy không phím tắt toàn cục (Wayland-native vẫn có Ctrl+Shift+… qua `buttre --ime`). LINUX_README thêm cấu hình niri

## [0.9.5-beta] — 2026-11-24

- linux (Wayland-native: KDE, sway, Hyprland, COSMIC): tick "Gõ thẳng không gạch chân" trong cửa sổ Cấu hình rồi đổi kiểu gõ ở tray/phím tắt là tự mất tick — tray lưu lại cả bản settings nó giữ trong bộ nhớ (cũ hơn file), ghi đè lựa chọn của cửa sổ Cấu hình; engine vẫn gõ không gạch chân tới lần khởi động sau. Giờ mỗi thay đổi của tray đọc lại file rồi chỉ ghi đúng trường của nó (`Settings::update`), các trường khác cửa sổ Cấu hình đã đổi được giữ nguyên

## [0.9.4-beta] — 2026-11-24

- linux: cửa sổ Cấu hình (`buttre --config`, và `buttre` trên máy IBus/fcitx5) crash ngay khi mở trên mọi desktop Linux ở 0.9.3-beta (`there is no reactor running, must be called from the context of a Tokio 1.x runtime`). Tray mới (`ksni`) bật feature `tokio` của zbus 5 cho cả build, mà Slint mở kết nối zbus 5 (đọc theme sáng/tối) ngoài Tokio runtime. `ksni` giờ dùng `async-io`
- linux: cửa sổ Cấu hình vẽ lệch vào một góc khung đen trên máy dùng Mesa GL phần mềm (máy ảo, máy chưa có driver GPU); giờ vẽ bằng CPU (renderer `software` của Slint — `SLINT_BACKEND` vẫn ghi đè được). Cửa sổ rộng 600px cho vừa dòng chữ dài nhất
- linux (IBus): người dùng Dvorak/Colemak/AZERTY gõ ra chữ rác khi chọn input source buttre — engine khai layout `us` nên GNOME ép bàn phím về US QWERTY. Giờ khai `default` (giữ layout của người dùng); đã kiểm Dvorak trên GNOME
- linux: `buttre --ime` tự thoát khi phiên dùng IBus/fcitx5 (cùng phán quyết làm tray đứng ngoài). Trên Hyprland/niri có `exec fcitx5` cùng `buttre --ime`, hai bên giành nhau input method của compositor — buttre thắng thì fcitx5 (thứ tray đã nhường) không gõ được gì
- linux: entry autostart có `TryExec` — gỡ gói xong phiên không còn cố chạy binary đã mất ở mỗi lần đăng nhập. LINUX_README thêm phần dọn file trong thư mục người dùng (kwinrc, autostart, dữ liệu)
- docs (Linux): KDE dùng buttre ở Virtual Keyboard cần `im-config -n none` nếu im-config đặt `GTK_IM_MODULE`/`QT_IM_MODULE` (Kubuntu có fcitx5); Plasma 5.27 cần bật Legacy X11 App Support cho phím tắt Ctrl+Shift — `install-linux-auto.sh` nhắc cả hai. Xung đột Ctrl+Shift đổi layout (`grp:ctrl_shift_toggle`). Danh sách app đã kiểm và giới hạn (app XWayland trên Wayland-native, Java qua IBus)

## [0.9.3-beta] — 2026-11-24

- linux (.rpm): không còn bắt buộc IBus (`Requires: ibus`) — trên openSUSE KDE việc này kéo IBus về và KWin chuyển sang IBus thay vì gợi ý chọn buttre; người dùng fcitx5 cũng bị cài thêm IBus. Giờ chỉ `Suggests: (ibus >= 1.5 or fcitx5)` (không tự cài; zypper giải `or` của Recommends bằng cách cài fcitx5 và bỏ qua `unless`). Script post-install/uninstall (`ibus write-cache`, cache icon) trước đây nằm trong bảng `scripts` mà cargo-generate-rpm không đọc nên chưa bao giờ chạy; giờ khai báo đúng `post_install_script`/`post_uninstall_script`. Nâng cargo-generate-rpm 0.14 → 0.21; bản này không nhận `-` trong version nên version rpm là dạng `0.9.3~beta` (xếp trước `0.9.3`, sau `0.9.2-beta` — nâng cấp từ gói cũ bình thường)
- linux (Wayland-native qua `zwp_input_method_v2`: COSMIC, sway, Hyprland): phím tắt Ctrl+Shift+Space / Ctrl+Shift+1…9 không chạy trên COSMIC — tray bắt phím bằng X11 grab, mà compositor không gửi phím cho Xwayland khi cửa sổ Wayland đang focus (KDE có gửi nên vẫn chạy). Giờ `buttre --ime` tự khớp các tổ hợp trong keyboard grab của nó (lúc ô nhập có focus) và làm như tray: ghi file kiểu gõ / bật-tắt, áp dụng ngay; đã kiểm trên COSMIC và sway 1.10. Bảng tổ hợp dùng chung một chỗ (`buttre_core::hotkey::chords`)
- linux (Wayland-native qua `zwp_input_method_v2`): ở kiểu gõ Nôm, Space/Enter/1–9 giờ chọn chữ Hán Nôm như IBus và KDE (chưa có cửa sổ danh sách trên giao thức này); trước đây phím chọn bị coi là phím ngắt từ
- linux (COSMIC, Pop!_OS 24.04): hướng dẫn cài — `im-config -n none` và autostart `buttre --ime`. Pop!_OS đặt sẵn `GTK_IM_MODULE=ibus` nhưng ibus-daemon không chạy trong phiên COSMIC, và app COSMIC không nhận IBus; `install-linux-auto.sh` in hướng dẫn này khi gặp COSMIC
- linux: gói .deb/.rpm không chạy được trên Ubuntu 26.04 mới cài — binary link `libxdo.so.3` mà gói không khai báo phụ thuộc (`error while loading shared libraries: libxdo.so.3`), ibus-daemon không spawn được engine. Tắt feature mặc định `libxdo` của `tray-icon`/`muda` (chỉ phục vụ mục Copy/Paste dựng sẵn trên Linux, buttre không dùng)
- linux: component IBus khai báo đúng phiên bản (kẹt ở 0.7.11-beta); LINUX_README thêm cách cài từ gói và bước đăng nhập lại / `ibus restart` để GNOME thấy engine mới
- linux (IBus): mỗi kiểu gõ là một input source riêng như macOS và Windows TSF — "buttre Telex", "buttre VNI", "buttre Chữ Nôm" và từng bàn phím TOML, đổi bằng Super+Space; chọn bàn phím khác là tắt. Telex giữ tên engine cũ `buttre` nên input source đã thêm vẫn còn (VNI/Nôm thêm một lần trong Settings). Danh sách engine do `buttre --ibus-engines` sinh mỗi lần ibus-daemon dựng cache (`<engines exec=…>`), nên TOML thêm sau có input source sau `ibus write-cache` + `ibus restart`. Menu của engine chỉ còn "Cấu hình buttre…" (bỏ radio kiểu gõ và mục English); engine IBus không còn đọc `Settings::enabled` hay file kiểu gõ — kiểu gõ lấy từ tên engine. Icon riêng cho từng kiểu gõ. ADR-0005
- linux: tray không còn ghi `ERROR Pipe server error: Pipe server is only supported on Windows` mỗi lần khởi động — pipe server (IPC với DLL TSF) chỉ còn được biên dịch và khởi chạy trên Windows
- linux (KDE Plasma): gõ được chữ Nôm — có cửa sổ chọn chữ hiện ngay dưới con trỏ (overlay `zwp_input_panel_v1`, vẽ bằng Pango nên tìm được font Hán/Nôm); Space/Enter chọn chữ đang sáng, 1–9 chọn theo số, ↑↓/PgUp/PgDn chuyển, Esc huỷ. Trước đây backend KWin bỏ qua danh sách candidate và phím chọn. Gói .deb khai báo thêm `libpangocairo-1.0-0`
- linux (KDE Plasma ≥ 6.7): "Thoát" trên tray không tắt được gõ tiếng Việt — KWin 6.7 bỏ thuộc tính D-Bus `VirtualKeyboard.enabled` mà buttre dùng để dừng `buttre --ime`. Giờ "Thoát" tắt bộ gõ trong settings (engine làm theo ngay); mở lại tray bấm "Bật bộ gõ" để gõ lại
- linux: bấm "Bật bộ gõ" (hoặc click tray) để tắt thì bộ gõ tự bật lại ngay — tray ghi lại file kiểu gõ với cùng giá trị, watcher của chính tray coi đó là "chọn kiểu gõ" và bật lại. File kiểu gõ giờ không bị ghi khi giá trị không đổi
- tray: kiểu gõ Nôm (và bàn phím TOML) đã chọn bị đổi về Telex mỗi lần tray khởi động — tray kiểm tra kiểu gõ đã lưu với danh sách chỉ có Telex/VNI; giờ kiểm tra với registry đầy đủ (bỏ stub `ConfigLoader` trong buttre-core)
- linux: 7 bộ gõ dân tộc đi kèm gói (Chăm, Chăm Akhar Thrah, Hmong, Khmer, Mường/Tày/Nùng, Tây Nguyên, Thái) giờ có sẵn ngay sau khi cài — trước đây gói chép chúng vào `/usr/share/buttre/keyboards` nhưng buttre chỉ tìm ở MỘT thư mục bàn phím (cạnh file chạy / thư mục làm việc / `~/.local/share/buttre/keyboards`) nên không bao giờ thấy. Bàn phím giờ gộp từ mọi thư mục theo thứ tự ưu tiên (`buttre_core::vietnamese::keyboard_dirs`), bản trong thư mục người dùng đè bản đi kèm cùng tên. Áp dụng cho menu tray, phím tắt Ctrl+Shift+4…0, engine IBus (`--ibus-engines`) và TSF/macOS
- linux (KDE Plasma, sway, Hyprland…): click chuột trái vào icon tray giờ bật/tắt bộ gõ, chuột phải mở menu — như Windows. Trước đây tray dùng libappindicator (backend Linux của `tray-icon`), vốn không báo sự kiện click nên mọi nút đều mở menu. Tray Linux giờ là StatusNotifierItem riêng (`ksni`, `shared/ui/sni_tray.rs`); binary Linux không còn link GTK/libappindicator. Cả hai tray (Windows, Linux) đổi click thành cùng một `TrayCommand` để xử lý một chỗ
- linux: nhận diện đường gõ (IBus / fcitx5 / Wayland-native / KDE) từ nhiều tín hiệu cùng lúc thay vì một thứ tự ưu tiên cố định — kwinrc của KWin, biến môi trường IM (`XMODIFIERS`, `GTK_IM_MODULE`, `QT_IM_MODULE(S)`), shell tự chạy IBus (GNOME, Cinnamon), daemon đang có trên D-Bus, và compositor có giao thức `zwp_input_method_v2` (sway/Hyprland) — `backend_detect::judge`. Sửa: lúc đăng nhập Ubuntu GNOME tray kiểm tra trước khi ibus-daemon kịp chạy nên dựng một tray buttre vô dụng trên thanh trên cùng; giờ phiên đã cấu hình IBus/fcitx5 mà daemon chưa lên thì buttre chờ (tối đa 30 giây lúc đăng nhập) rồi mới quyết. Tray Linux kiểm tra lại mỗi 5 giây và tự thoát khi IBus/fcitx5 nhận phần chọn kiểu gõ (ví dụ đổi Virtual Keyboard của KDE sang IBus). KDE chưa chọn buttre trong Virtual Keyboard: tray hiện thông báo hướng dẫn cách bật. `buttre --doctor` in đủ các tín hiệu và kết luận
- linux: fcitx5 bị nhận nhầm là IBus — frontend IBus của fcitx5 giữ tên D-Bus `org.freedesktop.IBus`/`org.freedesktop.portal.IBus` và ghi file địa chỉ IBus mang PID của chính nó, nên phiên chỉ có fcitx5 vẫn báo `ibus=true`; GNOME dùng fcitx5 mà không đặt biến môi trường có thể bị chọn đường IBus. IBus giờ chỉ tính khi tiến trình giữ tên/ghi file không phải fcitx5 (so PID qua `GetConnectionUnixProcessID`), và file địa chỉ có PID đã chết bị bỏ qua
- linux: `scripts/install-linux-auto.sh` viết lại — không tự đoán môi trường bằng thứ tự cố định nữa mà hỏi chính binary vừa build qua cờ mới `buttre --detect` (in một từ: `ibus`, `fcitx5`, `fcitx5-no-addon`, `wayland-native`, `kwin-unconfigured`, `none` — cùng kết luận tray dùng). Cài đủ bộ file như gói .deb/.rpm (bàn phím dân tộc, dữ liệu Nôm, `buttre-ime.desktop`, autostart), với fcitx5 tự build và cài addon `fcitx5-buttre`, rồi in đúng bước bật cho GNOME/Cinnamon/KDE/sway/Hyprland
- linux: addon fcitx5-buttre giờ được tìm trong mọi thư mục `XDG_DATA_DIRS` như fcitx5 (trước chỉ `/usr/share`, `/usr/local/share`, `~/.local/share` — NixOS bị báo nhầm "chưa cài addon")
- linux: `scripts/install-ibus.sh` ghi entry autostart chạy `buttre --autostart` (trước là `buttre` trần: lần đăng nhập đầu sau khi cài mở cửa sổ Cấu hình và không chờ IBus khởi động)
- linux: cài gói `.deb` lên máy dùng fcitx5 (Kubuntu 24.04 mặc định) không còn kéo IBus vào và làm `im-config` chuyển cả phiên sang IBus — gói chỉ còn `Recommends: ibus | fcitx5` thay vì bắt buộc IBus (KDE/sway/Hyprland gõ qua Wayland-native, không cần framework nào)
- linux: gói `fcitx5-buttre` không cài được cùng gói `buttre` (`trying to overwrite '/usr/share/icons/hicolor/128x128/apps/buttre-nom.png'`) — icon menu giờ chỉ nằm trong gói `buttre` (thêm `buttre-english.png`), `fcitx5-buttre` phụ thuộc `buttre` (cần từ điển Nôm và bàn phím trong `/usr/share/buttre`)
- `Cargo.lock` được commit để build từ mã nguồn tái lập được (trước đây bị gitignore: mỗi lần build lấy dependency mới nhất, đòi Rust 1.95 thay vì 1.90)
- docs: hướng dẫn build và cài từ mã nguồn cho mọi distro Linux (`docs/linux-build-from-source.md`; lệnh cài gói đã kiểm bằng build sạch trong container Debian 13, Ubuntu 24.04, Fedora, Arch, openSUSE Tumbleweed, Void, Alpine, NixOS); viết lại `README.md`

## [0.9.2-beta] — 2026-11-23

- windows (TSF): sửa gõ trong Telegram (và app Qt/IMM32 khác) — chữ gạch chân biến mất khi gõ Space. Từ được chốt rồi dấu cách được chèn riêng bằng `InsertTextAtSelection` ngoài composition, trong cùng một lần khoá văn bản; lớp tương thích IMM32 chỉ giao chữ cho app dưới dạng kết quả composition nên làm rơi cả từ. Giờ mọi chữ chốt (từ + dấu phân cách, ký tự Nôm đã chọn, phím engine trả lại) đi qua một composition được đóng ngay trong MỘT edit session (`CommitText`), như SampleIME của Microsoft; bỏ edit session `InsertText`
- windows (TSF): cửa sổ ứng viên Nôm hiện ở góc màn hình (100, 100) trên Chrome, Signal, Windows Terminal — `QueryTextExt` lấy `ITfContextView` bằng QueryInterface trên `ITfContext` (không bao giờ thành công) thay vì `GetActiveView`, nên chưa lần đo nào thành công ở bất kỳ app nào; app có caret Win32 (Notepad, Telegram) chỉ đúng nhờ fallback caret hệ thống. Lỗi của chính edit session giờ được ghi log. Bỏ edit session `SelectionRect` không dùng
- windows (TSF): chọn được buttre trong app 32-bit (Zalo) — TSF nạp DLL vào chính app nên app 32-bit cần DLL 32-bit, đăng ký CLSID ở registry view 32-bit. MSI giờ kèm `buttre_platform_x86.dll` (build `i686-pc-windows-msvc`) cạnh DLL 64-bit; `--register-tsf` đăng ký nó vào view 32-bit (gỡ đăng ký khi không có file), `--unregister-tsf` gỡ cả hai view. Build cần `rustup target add i686-pc-windows-msvc`

## [0.9.1-beta] — 2026-11-21

- build: sửa MSI và .deb/.rpm không build được với Rust 1.100 — Cargo đổi thư mục `OUT_DIR` (`build/<pkg>/<hash>/out`), `build.rs` chép `keyboards/*.toml` và `buttre_nom.db` vào `target/release/build/` thay vì `target/release/`; giờ tìm thư mục `build` gần nhất thay vì lùi cố định 3 cấp
- windows (TSF): mỗi kiểu gõ là một bàn phím Windows riêng — "buttre Telex", "buttre VNI", "buttre Chữ Nôm" và từng bàn phím TOML — chọn bằng Win+Space như mọi bàn phím khác. Kiểu gõ lấy theo profile đang bật (`OnActivated`/`GetActiveProfile`), không còn đọc `Settings::input_method`. Telex giữ GUID profile cũ nên bàn phím đã thêm trước đó vẫn còn; GUID của các kiểu khác tính cố định từ id (`tsf/profiles.rs`), TOML thêm sau có profile khi đăng ký lại
- windows (TSF): Ctrl+Shift+1…9 chuyển sang bàn phím buttre thứ N (1 Telex, 2 VNI, 3 Nôm, …) và bật buttre; Ctrl+Shift+` tắt buttre (gõ thẳng, bàn phím giữ nguyên) — Ctrl+Shift+0 cũng tắt nhưng Windows thường chặn tổ hợp này. Bật/tắt chung cho mọi ứng dụng (global compartment của TSF), không ghi file
- windows (TSF): icon buttre cạnh chữ ENG trên thanh tác vụ (`GUID_LBI_INPUTMODE`): icon kiểu gõ khi bật, "E" khi tắt; bấm trái bật/tắt, bấm phải mở menu "Cấu hình buttre…" / Bật–Tắt
- windows: bản TSF không còn tray — đã thêm bàn phím buttre thì `buttre` mở cửa sổ Cấu hình, chạy lúc đăng nhập thì thoát im lặng; tray chỉ còn ở bản Hook (chưa thêm bàn phím buttre nào, hoặc `buttre --hook`). Bỏ chế độ TSF + hook chạy cùng lúc và `Settings::hook_fallback`; app hook chạy riêng vẫn đứng yên trong app đang dùng bàn phím buttre (`transport_claim`)
- installer (macOS): bộ cài `buttre-<version>-macos.pkg` — bấm đúp là cài, nút Customize của Installer.app chọn bàn phím như MSI Windows: Telex, VNI, Chữ Nôm chọn sẵn, từng bàn phím TOML không chọn. App vào `/Library/Input Methods`, mỗi bàn phím được chọn bật ngay trong phiên người đang đăng nhập; cài xong khởi động lại `imklaunchagent` của người dùng — bản đang chạy giữ trạng thái của bundle cũ, bàn phím hiện trong menu nhưng không gõ được tới khi khởi động lại máy (`install.sh` cũng vậy); bật lỗi không làm hỏng cả bộ cài. Cài đè dừng bản đang chạy và xoá bản cũ trước (file thừa trong bundle làm hỏng chữ ký). `hosts/macos/build_pkg.sh` build từ `Buttre.app` đã build, danh sách bàn phím và tên lấy từ chính bundle; release ký Developer ID Installer + notarize khi có secret `MACOS_INSTALLER_CERT_P12_BASE64`, không có thì chỉ phát hành zip như trước. `buttre --install [method…]` nhận danh sách kiểu gõ (không đối số = Telex/VNI/Nôm như cũ; kiểu gõ không có trong bundle → lỗi, không đụng tới TIS)
- installer (Windows): bước chọn bàn phím — Telex, VNI, Chữ Nôm chọn sẵn, 7 bàn phím TOML không chọn (vẫn đăng ký, thêm sau được trong Settings); mục chọn sẵn "Tắt Ctrl+Shift đổi bàn phím của Windows" (để Ctrl+Shift+1…9 của buttre không bị Windows giành). Bàn phím được chọn thêm vào danh sách của người cài bằng `buttre --add-keyboard <id>` (chỉ dưới ngôn ngữ có sẵn trong danh sách của người dùng — không bao giờ thêm ngôn ngữ mới). Sửa luôn lỗi link MSI có sẵn từ trước (`LGHT0311`: chuỗi tiếng Việt không vừa codepage 1252) bằng `buttre.wxl` codepage UTF-8
- config (Windows): ẩn "Gõ thẳng không gạch chân" — chỉ IBus/Wayland/macOS đọc `use_preedit`, backend Hook lẫn TSF bỏ qua; giá trị vẫn được giữ nguyên khi lưu từ Windows
- windows (TSF): sửa luồng phím — phím nào `OnTestKeyDown` không nhận thì `OnKeyDown` không bao giờ chạy, nên nhánh Backspace/Enter trong `OnKeyDown` là code chết. (1) Backspace giữa từ đi thẳng vào ứng dụng, xoá chữ mà engine vẫn giữ, phím dấu sau đó làm chữ đã xoá hiện lại — giờ Backspace được nhận khi đang có composition; xoá hết chữ thì composition được xoá trống rồi mới đóng (trước đây chữ cuối bị chốt lại thay vì xoá). (2) Enter, Tab, Delete, mũi tên, phím tắt (Ctrl+V…) giữa từ tới ứng dụng khi composition còn mở: dòng mới/dán rơi vào trong composition rồi bị lần cập nhật sau ghi đè, engine mang phím của từ cũ sang từ mới — giờ chốt từ (đồng bộ) ngay trong `OnTestKeyDown` trước khi ứng dụng xử lý phím; chỉ phím bổ trợ/khoá/IME không chốt. (3) `key_busy` chỉ xoá ở `OnKeyUp` vốn không bao giờ chạy, nên sau phím đầu tiên chuyển focus không còn đóng composition; đóng cả khi chuyển sang document khác cùng thread (tab Notepad), không chỉ khi mất focus hẳn. (4) Đóng composition không còn kéo con trỏ về cuối từ khi người dùng click ra chỗ khác. (5) Phím đã nhận mà engine trả `DoNothing` thì gõ ra nguyên ký tự thay vì mất. (6) Nhánh phím reset không còn giữ borrow `RefCell` của engine qua lời gọi COM (re-entrancy dưới `panic = "abort"` sẽ làm sập app chủ)
- windows (TSF): có host không bao giờ gọi `OnTestKeyDown` mà đưa mọi phím thẳng vào `OnKeyDown` (Notepad: 0 so với 459 lần đo được), nên giá trị trả về của `OnKeyDown` quyết định phím có bị nuốt. `OnKeyDown` giờ tự áp đúng quy tắc nhận phím của `OnTestKeyDown`: phím không nhận thì trả lại ứng dụng (chốt từ trước nếu phím tác động lên văn bản) — trước đó Backspace sau khi từ đã chốt bị nuốt hết
- windows (TSF): đăng ký thêm category `GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT` và `GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT` (mọi IME bàn phím có sẵn của Windows đều khai báo) — thiếu chúng, Windows Terminal không bao giờ nạp buttre. Cần cài/đăng ký lại để có hiệu lực
- windows (TSF): chọn chữ Nôm xong con trỏ không còn nằm giữa chữ — TSF đo vị trí theo đơn vị UTF-16 còn buttre đếm theo ký tự, mà phần lớn chữ Nôm (𡗶) ngoài BMP chiếm 2 đơn vị, nên con trỏ rơi giữa cặp surrogate và phím gõ tiếp làm vỡ chữ. Đổi đơn vị một lần trong `write_text_with`
- windows (TSF): cửa sổ ứng viên Nôm giờ là owned window của cửa sổ ứng dụng (`ITfContextView::GetWnd`, không có thì `GetFocus`) theo yêu cầu IME của Microsoft, tự tạo lại nếu owner đóng làm nó mất theo; khi chưa có composition thì đo vị trí theo con trỏ (selection) thay vì rơi về (100, 100) ở góc màn hình, app từ chối edit session đồng bộ thì đo trễ rồi tự dời cửa sổ. Chưa kiểm chứng trên Windows Terminal
- scripts: `build-tsf.ps1 -Install` báo `--register-tsf failed (code )` dù đăng ký thành công — `buttre.exe` là GUI-subsystem nên PowerShell không chờ, giờ chờ bằng `Start-Process -Wait`; `check-tsf-status.ps1` mục 4 hỏng vì `$preloadKey` chưa từng được khai báo
- windows (Hook): sửa gõ trên Notepad Windows 11 — Nôm không hiện ứng viên (cả dòng ứng viên biến thành `))))))`), Telex/VNI gõ nhanh hoặc khi Space sửa từ thì mất/lặp dấu. Editor của Notepad (`RichEditD2DPT`) đọc sai `SendInput` khi hàng đợi phím dồn: mọi ký tự Unicode trong một lô ra thành ký tự CUỐI cùng, phần lớn Backspace bị rơi (giãn ≤5 ms/phím vẫn hỏng). EVKey/UniKey chế độ hook dính đúng lỗi này. Khi control đang focus là `RichEditD2DPT`, hook gửi chữ bằng `WM_KEYDOWN(VK_BACK)` + `WM_CHAR` post thẳng vào editor; phím lẽ ra đi thẳng (chữ không biến đổi, Backspace thường) cũng đi chung kênh này để giữ đúng thứ tự (message post luôn được xử lý trước phím còn trong hàng đợi). Ctrl+Shift+Z vẫn dùng `SendInput`. Enter/mũi tên/phím tắt vẫn đi đường thường: chữ gõ ngay sau chúng trong lúc Notepad còn lag vẫn có thể vượt lên
- windows (Hook): dòng ứng viên Nôm chèn vào văn bản bỏ ngoặc quanh nghĩa (`1𡗶 trời` thay `1𡗶 (trời)`) — mỗi ký tự inline phải gõ rồi xoá lại ở mỗi phím, trên Notepad Windows 11 mỗi ký tự tốn vài ms (đo: ~210 → ~150 ms/phím với 5 ứng viên). Cửa sổ ứng viên của TSF/IBus/macOS không đổi
- build: Rust 1.100 không còn biên dịch `objc2 0.4` (kéo vào bởi winit 0.29) trên macOS — code tray tách sang `tray_app.rs`, chỉ biên dịch ngoài macOS, và `winit` thành dependency không-macOS (trên macOS binary `buttre` chỉ là helper cửa sổ Cấu hình; ADR-0003)
- deps: `rusqlite` 0.30 → 0.43 (SQLite đóng gói ≥ 3.54, vá RUSTSEC-2026-0459); bỏ `chrono` (không dùng) khỏi `buttre-platform` và `thiserror` (không dùng) khỏi `buttre-engine`; `deny.toml` bỏ qua RUSTSEC-2026-0543 (chrono qua Slint, chưa có bản thay)
- ci: sửa lint clippy mới (`chunks_exact_mut` → `as_chunks_mut`, FFI `buttre_engine_select_method` thành `unsafe extern "C"` kèm `# Safety`)
- ci: sửa job IBus chập chờn — log engine (mỗi tiến trình một file, ghi từng phím ở mức debug) cho thấy ibus-daemon tự đổi engine toàn cục về `xkb:us::eng` vài giây sau khi khởi động (FocusOut → Disable → Destroy, không client nào yêu cầu); khi việc đó rơi vào giữa kịch bản thì mọi phím sau đi vào xkb (0/7). Script smoke chạy daemon không panel và chỉ bắt đầu gõ khi buttre giữ là engine hiện hành 6 giây liên tục

## [0.8.0-beta] — 2026-11-20

- ci: release có job `build-macos-app` build `Buttre.app` ký Developer ID + notarize trên keychain tạm, đính kèm `buttre-<version>-macos-app.zip` vào release; thiếu secret Apple thì job fail thay vì phát hành bản chưa ký. `build_app.sh` nhận thêm `MACOS_NOTARY_KEYCHAIN`. Job CI `macos-imkit` build với version `dev` (SHA commit không phải bundle version hợp lệ nên script từ chối)
- macos: "Gõ thẳng không gạch chân" giờ hoạt động — Telex/VNI chốt chữ ngay khi gõ, sửa dấu bằng `insertText:replacementRange:` thay cho marked text. Trước khi thay, host đọc lại đúng đoạn chữ trước con trỏ (`attributedSubstringFromRange:`); lệch (con trỏ đã di chuyển, app không đọc lại được) thì không đụng gì, bắt đầu từ mới và gõ lại phím đó. App không báo được `selectedRange` vẫn dùng gạch chân; Nôm luôn gạch chân (cần bảng ứng viên). Click chuột kết thúc từ đang gõ. FFI v4: `ButtreKeyResult.replaced` + `buttre_engine_sync_client`
- macos, linux (IBus/Wayland): "Xóa lùi theo phím thô" giờ có tác dụng — trước đây chỉ bàn phím của tray (backend Hook) áp `backspace_mode`; engine của IMKit/IBus/Wayland bỏ qua. Ở chế độ gạch chân Backspace giờ cũng bỏ phím thô cuối (`vieetj` ⌫ → `viêt`) thay vì luôn xoá theo ký tự hiển thị
- engine bridge: chuyển sang Nôm khi đang gõ thẳng không còn ánh xạ nhầm composition thành hành động gõ thẳng; phím điều hướng/phím tắt ở chế độ gõ thẳng kết thúc từ, để phím dấu sau đó không sửa lùi lên chữ không liên quan
- macos: sửa bấm "Cấu hình buttre…" trên menu input không mở cửa sổ Cấu hình — trên macOS crate `single-instance` `flock` một FILE theo đúng tên truyền vào, nên tên trần `buttre-config` rơi vào thư mục hiện hành; helper do IMKit spawn chạy ở `/` nên tạo file lock thất bại và thoát ngay. Lock giờ là đường dẫn tuyệt đối `~/Library/Application Support/buttre/buttre-config.lock` (cạnh `settings.toml`), nên chống mở hai cửa sổ cũng đúng bất kể cwd
- linux: addon fcitx5 giờ có package riêng `fcitx5-buttre-*.deb` trong release (Debian/Ubuntu) — cài là menu kiểu gõ hiện ngay trên panel fcitx5, không cần build từ source; kèm `libbuttre_ffi.so` tự chứa (RPATH `$ORIGIN`), Depends tự tính qua shlibdeps. Fedora/RPM vẫn build từ source (ABI C++ của fcitx5 khác theo distro). CI thêm job compile addon để hỏng header là biết ở PR, không đợi tới release
- macos: sửa `Buttre.app` đã cài nhưng không xuất hiện trong Input Sources — bundle ID chuyển sang dạng IMKit tương thích `org.dxsl.inputmethod.buttre`, khai báo ngôn ngữ đích `vi`, và build từ chối metadata làm macOS không thể phân loại bộ gõ; test FFI được cô lập để không còn phụ thuộc hoặc ghi đè kiểu gõ hiện tại của người dùng
- macos: sửa luồng chạy IMKit — (1) bôi đen rồi Cmd+C/Cmd+X, Shift+mũi tên, Tab… không còn xoá vùng chọn: engine chỉ trả `preedit` khi marked text thật sự đổi (`setMarkedText:@""` khi không có marked text sẽ thay thế vùng chọn); (2) phím không ra chữ (keypad Enter, F-key, phím ISO/JIS, dead key) chốt từ đang gõ trước khi tới app thay vì để app ghi đè làm mất chữ; (3) từ điển Nôm và keyboard đóng gói trong `Contents/Resources` giờ được nạp; (4) Nôm có bảng ứng viên `IMKCandidates` (↑/↓, Space/Enter/1–9/click chọn, Esc huỷ); (5) phím đọc theo ký tự của layout hiện tại (`event.characters`) nên Dvorak/AZERTY/Colemak gõ đúng; log ở `~/Library/Logs/buttre/imk.log`. FFI macOS lên v3 (`process_char`, `preedit` nullable, candidate API; bỏ `process_key`/`set_method`/`set_enabled`)
- macos: mỗi kiểu gõ giờ là một input source riêng trong menu bàn phím (buttre Telex, buttre VNI, buttre Chữ Nôm, và từng keyboard dân tộc đóng gói — Chăm, H'Mông, Khmer, Mường/Tày/Nùng, Tây Nguyên, Thái), ngang hàng ABC, đổi bằng click hoặc Ctrl+Space; bỏ mục English (tắt tiếng Việt = chọn ABC) và bỏ menu lệnh IMKit. Mode cũ `buttre Vietnamese` không còn — sau khi cài phải đăng xuất/đăng nhập rồi thêm các mode mới trong System Settings. FFI: `buttre_engine_select_method` thay `buttre_engine_menu`/`activate_menu_item`; macOS bỏ qua `Settings::enabled`
- macos: icon trên thanh menu đúng theo từng kiểu gõ (Telex/VNI/Nôm dùng icon riêng như tray Windows/Linux; keyboard đóng gói dùng `metadata.icon` nếu có, không thì icon custom) và không còn bị phóng to/méo — build sinh TIFF 16pt (16px + 32px @2x) thay vì dùng thẳng PNG 128px gắn ~23 dpi (≈390pt)
- engine: học thông minh giờ hoạt động trên MỌI backend — TSF, IBus, Wayland-native — không chỉ Windows Hook. Composition mode thu thập tín hiệu ở thời điểm chốt từ (`ConfirmComposition`/flush); learning.toml giờ an toàn với nhiều tiến trình ghi cùng lúc qua merge-on-write (union additive, không clobber; file hỏng thì từ chối ghi thay vì ghi đè bằng rỗng). Toggle "Học thông minh" áp dụng ngay không cần restart trên mọi backend; engine Linux + mỗi ứng dụng TSF có thread ghi riêng ngoài đường phím (xem [`ADR-0001`](docs/adr/0001-learning-additive-only-record-replay-invariant.md) để hiểu định nghĩa).
- linux: sở hữu kiểu gõ per-platform (ADR-0003 phương án C) — trên IBus/fcitx5(có addon)/macOS, menu của OS là nơi chọn kiểu gõ, buttre không dựng tray, `buttre` lệnh không tham số mở cửa sổ Cấu hình, thay vào đó hiển thị cửa sổ Cấu hình khi chạy không tham số. Wayland-native và Windows vẫn dựng tray. Flag `--autostart` phân biệt login launch với click: trên nền tảng OS-owned nó thoát im lặng, trên Buttre-owned nó khởi động tray. Engine Linux tự áp dụng `Settings::enabled` khi cấu hình được chỉnh sửa bằng tay hoặc bởi tray (file-watch + `macro_sync.rs`). Radio English ở menu IBus thành lệnh toggle `Settings::enabled` (qua `command_state`). `--doctor` in owner + surface để giúp chẩn đoán. Cửa sổ Cấu hình bỏ ô chọn kiểu gõ trên nền tảng OS-owned, ẩn autostart checkbox trên nền tảng không có tray
- windows: sửa Ctrl+Shift+Z không ăn trên backend Hook — nguyên nhân không phải xung đột phím tắt với app mà là phím do buttre tự inject bị chính modifier người dùng đang giữ biến thành shortcut. Hotkey được poll từ vòng lặp tray mỗi 50 ms nên khi inject diễn ra, Ctrl và Shift vẫn đang bị giữ vật lý; app nhận `Ctrl+Shift+Backspace` (xoá cả từ trước trong Word và VS Code, âm thầm mất chữ thay vì thay chữ) và phần Unicode bị đẩy sang accelerator thay vì chèn vào văn bản. Đây là đường inject duy nhất trong hook có modifier đang giữ. Cách sửa: gộp **nhả modifier + payload + nhấn lại** vào **một lần `SendInput` duy nhất**. Windows bảo đảm các event trong cùng một lần gọi không bị chen ngang bởi input khác (kể cả phím thật của người dùng), nên trạng thái bàn phím không thể đổi giữa batch và bước nhấn lại không cần đọc lại trạng thái phím — điều bắt buộc, vì `SendInput` cập nhật luôn async key state nên sau khi tự nhả Ctrl thì không còn cách nào biết người dùng còn giữ hay không. Tách nhả và nhấn lại thành hai lần gọi (thử rồi, đã bỏ) khiến bước nhấn lại đọc chính cái nhả của mình và không nhấn lại gì cả, để hệ thống tưởng người dùng đã thả tay và **mọi lần nhấn lặp lại của chord bị nuốt** (lần đầu ăn, lần hai thành `z` trơn). Đảo có tác dụng ngay lúc nhấn, không phải chờ thả phím. Đổi chord khác không giải quyết được, miễn là chord còn chứa Ctrl hoặc Alt

- windows: Ctrl+Shift+Z (đảo từ vừa gõ giữa nguyên văn/bỏ dấu) chạy được trên backend TSF — trước đây chỉ nối vào backend Hook, mà Windows lại chạy TSF trước nên với hầu hết người dùng nút này không làm gì cả. Ba lớp chặn đều được mở: TSF không đăng ký hotkey toàn cục nữa (RegisterHotKey giữ phím lại, không cho tới app đang focus) mà tự bắt chord trong tiến trình app; `should_ignore` cho Ctrl+Shift+Z đi qua; và `Keyboard::toggle_composition` mới xử lý được chế độ composition vốn không có cửa sổ multiword. Đảo hai chiều, lặp được, giữ nguyên chữ hoa, và lựa chọn nguyên văn theo tới lúc chốt từ (nhấn dấu cách ra đúng phím thô, không phải dạng bỏ dấu). Phạm vi: chỉ từ đang gõ dở — từ đã chốt vào tài liệu thì ngoài tầm với. Khi không có gì để đảo, phím rơi xuống cho app xử lý nên Ctrl+Shift+Z "redo" của editor vẫn hoạt động

- engine: bỏ dấu tự do (gõ hết chữ rồi mới bỏ dấu, kiểu Unikey) chạy được với nhóm từ `đ` âm tiết mở trong Telex — `dads`→`đá`, `did`→`đi`, `duadf`→`đùa`, `daodj`→`đạo`. Trước đây dấu `đ` chỉ nổ khi còn nguyên âm phía sau chữ `d` thứ hai, nên 20/44 từ `đ` thông dụng không gõ được theo thứ tự này (VNI không dính vì phím `đ` là chữ số 9). Đánh đổi: `dad`/`dads` giờ ra `đa`/`đá` — trùng nghĩa không tách được bằng từ điển, lối thoát là double-key undo như `reset`→`rết`; đo trên corpus 9.858 từ tiếng Anh chỉ thêm 4 từ cần escape, không từ nào mất khả năng gõ
- engine: VNI bỏ dấu tự do không còn phụ thuộc thứ tự phím — dấu suy ra không liền kề chỉ cần hợp lệ về cấu trúc thay vì phải có trong từ điển 7.889 âm tiết (`dech91`→`đéch` như `d9ech1`). Phím chữ số không thể nằm trong từ tiếng Anh nên cổng từ vựng ở nhánh này không bảo vệ được gì, chỉ chặn nhầm tiếng lóng/tên riêng/phương ngữ
- engine: gõ tắt `đt`/`đc`/`đhqg` với dấu `9` đặt cuối (`dt9`) không còn bị hoàn nguyên về phím thô khi nhấn dấu cách — chốt biên từ giờ miễn trừ dạng viết tắt `đ`, vốn không bao giờ có dấu thanh để thỏa điều kiện cũ
- test: golden corpus thêm nhãn `FreeToneMarking` (+193 case mỗi kiểu gõ) và test bất biến "thứ tự phím không đổi kết quả"; bộ dữ liệu `buttre-test` thêm 353 case bỏ dấu tự do

## [0.7.11-beta] — 2026-07-25

- linux: tải custom keyboard
- linux: gõ được trên Wayland/fcitx5
- linux: đồng bộ kiểu gõ giữa tray/cửa sổ Cấu hình và radio trên menu IBus
- linux: tùy chọn bật/tắt gạch chân với các app hỗ trợ

## [0.7.10-beta] — 2026-07-21

- linux: sửa tray app crash ngay khi mở

## [0.7.9-beta] — 2026-07-20

- engine: gõ tắt kiểu "đt"/"đc"/"đkkd" chạy được ngay không cần tự định nghĩa
- windows: sửa TSF nuốt ký tự phân giới ở cuối composition (`xin.` ra `xin`, dấu `.` biến mất) — `VietnameseEngine::process_key` trước đây chỉ lấy action đầu tiên trong `Vec<Action>`, bỏ luôn `Commit(dấu phân giới)` đi kèm `ConfirmComposition`; giờ áp dụng đủ toàn bộ vector. Đồng thời vá race ẩn do fix này mở ra: `write_text` gộp các lần ghi liên tiếp qua `pending_edit` để tối ưu, nhưng nếu session ghi từ vừa xác nhận chưa kịp chạy thì lần ghi dấu phân giới kế tiếp sẽ ghi đè lên nó thay vì tạo session riêng — mất luôn cả từ. `end_composition` giờ luôn làm mới `pending_edit` trước khi trả về (đóng #4)
- engine: thêm gõ tắt (macros.toml)
- tray: thêm "Tùy chọn → Gõ tắt" bật/tắt gõ tắt ngay lập tức + menu "Quản lý gõ tắt" mở macros.toml để xem/tự sửa
- core: bất biến record-replay cho học cá nhân hóa - toggle literal trên raw dạng undo xóa pref cũ thay vì ghi pref không thể replay
- test: guard hai-phiên chống lớp bug "học xong thì gõ khác đi" — gõ 10k từ Anh (double-key escape) + toàn bộ corpus telex qua 3 phiên chung learning store, chạy trong CI
- tray: thêm "Tùy chọn → Học thông minh" bật/tắt học cá nhân hóa ngay lập tức
- tray: đăng ký/hủy autostart theo OS (Windows Run key, Linux XDG autostart)
- tray: thêm menu "Từ đã học" mở learning.toml để xem/tự sửa; file có hướng dẫn ngay đầu
- tool: `buttre-test explain <method> <raw> [--learning]` — chẩn đoán từng tầng (pref/overlay/undo/gate), nạp learning.toml thật
- engine: sửa "yes" không gõ được trên máy đã bật learning — bỏ tự ghi pref literal từ double-tap undo
- engine: dấu thanh trên vần khuyết "ye"/"ie" đặt vào e — "yes" ra "yé" như Unikey, không còn "ýe"
- engine: sửa lớp từ tiếng Anh không gõ được (rows, towns, owns, lows) — cặp hủy transform (ww) không còn bị hồi sinh khi có phím dấu theo sau
- engine: undo dấu không còn nuốt phím dấu bị ghi đè trước đó ("meterss" ra "meters", không phải "metes")
- test: guard 10.000 từ tiếng Anh thông dụng — mọi từ phải gõ được bằng gõ thẳng hoặc double-key escape, chạy trong CI chống tái phát
- engine: sửa "quo7t1"/"quowts" không ra "quớt" — quy tắc ghép uo→ươ không còn chiếm chữ u thuộc phụ âm đầu "qu"

## [0.7.7-beta] — 2026-07-07

- engine: undo giữa từ giờ là chung cuộc đến hết từ (chuẩn Unikey)
- linux: engine đăng ký đúng với ibus-daemon (private bus + Factory)
- linux: sửa semantics preedit — composition dựng dần có gạch chân, commit đúng ở dấu cách/dấu câu
- linux: thêm backend Wayland-native cho sway/Hyprland/KDE
- linux: đổi kiểu gõ Telex/VNI/Nôm từ tray áp dụng ngay vào engine đang chạy, không cần restart
- linux: ô mật khẩu bypass engine; không tap phím toàn cục ở cả hai backend
- macos: FFI v2 (`ButtreKeyResult`) map thẳng vào IMKit; semantics composition dùng chung với Linux; kèm header C
- ci: job integration Linux chạy ibus-daemon thật + headless sway để chống hồi quy

## [0.7.6-beta] — 2026-07-04

- engine: hỗ trợ gõ w thay ư sau phụ âm đầu
- engine: w đầu từ giữ literal cho từ tiếng Anh
- engine: kết quả w không attested tự trả về literal
- engine: sửa mất một chữ s cuối từ tiếng Anh
- engine: sửa từ VNI có dấu bị trả raw khi commit
- engine: thêm từ lóng thông dụng vào từ điển chứng thực
- engine: compose nhanh gấp 5 lần nhờ bỏ allocation
- engine: pipeline executor giảm còn 592 ns mỗi phím
- engine: opt-level 3 riêng cho crate engine
- bench: thêm benchmark so sánh với engine tham chiếu
- bench: đo steady-state, sửa số liệu bị thổi phồng

## [0.7.5-beta] — 2026-07-03

- hook: xử lý lỗi gõ trong Chrome bị lặp ký tự
- hook: UIA lỗi hoặc timeout tự rơi về đường backspace cũ
- hook: passthrough tự nhiên cho ký tự commit không biến đổi
- hook: passthrough giúp app nhận scancode thật, tốt cho game, terminal, RDP
- tsf: thêm chế độ phục hồi khi app tự kết thúc composition giữa chừng
- tsf: ghi đè tại chỗ thay vì chèn ký tự sau phần đã commit
- tsf: đếm ký tự thay vì byte cho previous_length và last_text_len
- tsf: không ghi đè previous_length khi tái dùng edit-session đang chờ
- engine: hoàn thiện kiến trúc event-sourcing, nguyên tắc raw keystroke là event log
- engine: thay temp_english_mode latch một chiều bằng tái suy diễn mỗi phím
- engine: sửa lỗi dấu thanh đến sau transform, ví dụ vietj + e thành việt
- engine: double-tap undo vẫn literal, data-class không nhấp nháy
- engine: thêm sửa lỗi cuối cùng tại ranh giới từ
- engine: mark suy luận không liền kề mà dấu thanh chưa đến, phục hồi về literal
- engine: áp dụng đồng nhất cho Hook multiword và TSF ConfirmComposition
- hook: thêm phím tắt Ctrl+Shift+Z đảo literal và composed cho từ đang gõ
- hook: thêm chord-exemption giữ Ctrl, Shift không reset engine
- hook: thêm focus-guard, alt-tab trước khi bấm hotkey sẽ không làm gì
- core: thêm cài đặt backspace_mode raw, xóa theo phím thô
- core: thêm học cá nhân hóa lưu vào learning.toml
- core: tắt được qua cài đặt learning_enabled
- core: âm tiết gõ đủ ba lần riêng biệt sẽ tự chứng thực cho người dùng
- core: hành động chủ ý như double-tap undo, toggle cũng được ghi nhớ ưu tiên
- engine: mở rộng coda k cho lớp địa danh như đắk, lắk
- engine: làm chặt lớp trigger của cổng chứng thực
- engine: đóng băng số field bool trên TypingContext bằng test purity_audit
- test: thêm test tương tác xuyên phase cho un-latch, boundary-repair, toggle
- test: regen golden snapshot thêm chín âm tiết lớp coda-k
- engine: nhúng bảng 7884 âm tiết thật từ từ điển ibus-bamboo
- engine: mark suy luận không liền kề chỉ giữ khi âm tiết có thật
- engine: áp dụng cổng chứng thực cho cả Telex và VNI
- engine: thêm hoàn tác không liền kề khi gõ lại đúng phím trigger
- engine: chấp nhận va chạm âm tiết thật theo thiết kế, không phân biệt được tiếng Anh
- test: mở rộng golden snapshot Telex/VNI với các từ tiếng Anh mới
- hook: sửa lỗi record_output_hwnd bỏ sót ở nhánh passthrough
- tsf: sửa rò rỉ COM reference trên đường phục hồi khi lỗi
- hook: bỏ qua Shift đồng bộ khi người dùng đang giữ phím Shift

## [0.7.4-beta] — 2026-06-19

- hook: sửa lỗi rớt phím khi gõ nhanh
- hook: try_write bỏ qua phím khi tranh chấp lock gây lệch buffer
- hook: đổi sang write blocking, chịu poison, không bao giờ bỏ phím
- hook: sửa lỗi nhảy ngược lên dòng trên khi nhấn Enter rồi gõ tiếp
- hook: đổi sang reset blocking, ép KEYBOARD_DIRTY để luôn reset đúng ranh giới
- hook: backspace nhận biết grapheme, xóa đúng một ký tự hiển thị
- hook: vẫn cho phép sửa lại từ đang gõ thay vì reset sạch
- hook: thêm cửa sổ nhiều từ kiểu Unikey, backspace xuyên dấu cách
- hook: sửa được một đến hai từ trước đó qua dấu cách
- hook: giữ ba từ gần nhất trong window, từ cũ hơn đóng băng
- hook: hard-reset khi Enter, mũi tên, hoặc chuột để tránh lệch con trỏ
- hook: chỉ áp dụng cho backend hook Telex/VNI, TSF và Nôm giữ đường cũ
- engine: chặn O(n bình phương) bằng giới hạn độ dài âm tiết recompute
- engine: sửa lỗi bỏ dấu khi phụ âm đầu trùng phím thanh Telex
- engine: dùng trailing-run detection đúng theo Unikey và OpenKey
- engine: sửa fallback tiếng Anh cho nguyên âm lặp xuyên ranh giới phụ âm
- engine: chỉ bắn luật non-adjacent khi phần trước là âm tiết Việt hoàn chỉnh
- engine: bỏ luật w thành ư ở đầu từ
- engine: nâng cấp bảng âm vị, port từ Unikey VSeqList và VCPairList
- engine: bổ sung đầy đủ nuclei và ràng buộc nucleus-coda
- engine: sửa lỗi từ chối nhầm iê cộng p hoặc c
- engine: English fallback kiểm tra hợp lệ trước khi trả kết quả
- engine: âm tiết không hợp lệ trả về literal và bật chế độ tiếng Anh
- engine: sửa VNI gõ dấu thanh trước transform, ví dụ huyen26 thành huyền
- engine: thêm dạng bare uye cho nguyen64 và quyen26
- engine: hỗ trợ đ không liền kề khi d cuối tạo thành đ
- engine: chỉ bắn khi âm tiết có coda hoặc dấu thanh, giữ dad là tiếng Anh
- engine: z xóa dấu theo chuẩn Telex
- engine: z và dz đầu từ làm phụ âm cho văn phong informal
- engine: giữ âm tiết hợp lệ khi kéo dài ký tự trong chat, văn chương
- engine: nối đuôi lặp literal thay vì fallback cả từ

## [0.7.1-beta] — 2026-06-14

- engine: tái cấu trúc recompute từ 12 xuống 7 giai đoạn
- engine: gộp bảng dấu thanh và logic vị trí vào tone module
- engine: pipeline config-driven cho Telex, VNI, VIQR và Nôm
- engine: segment mode và validator chọn qua config, không hardcode
- engine: English fallback dùng validation trước khi chấp nhận kết quả
- engine: undo giữ nguyên transform đã áp dụng
- engine: hiệu năng khoảng 250ns đến 8 micro giây mỗi lần gõ
- installer: sửa lỗi cài đặt Windows TSF, macOS FFI, Linux IBus

## [0.6.2-alpha] — 2026-01-13

- engine: sửa lỗi bỏ digit kiểu H2O trong nhập alphanumeric
- engine: cải thiện giữ nguyên literal-mark

## [0.6.1-alpha] — 2026-01-10

- hook: sửa lỗi desync backspace xuyên từ
- hook: mở rộng phát hiện separator

## [0.6.0-alpha] — 2026-01-05

- engine: mốc kiến trúc core, pipeline 12 giai đoạn
- engine: thêm PGO, khoảng 1 micro giây mỗi lần gõ
- engine: thêm gõ linh hoạt bằng permutation
- engine: thêm đồng bộ xuyên từ
- platform: thêm backend hybrid Hook cộng TSF
- engine: thêm retrofix và undo

## [0.2.0-alpha] — 2025-12-27

- engine: tối ưu hiệu năng VNI bằng bảng dấu thanh tính sẵn
- engine: thêm phát hiện range-based
- engine: thêm PGO cho engine core

## [0.1.0-alpha] — 2025-12-19

- engine: hỗ trợ phương thức Telex, VNI, Nôm
- platform: hỗ trợ Windows Hook và TSF, Linux IBus, macOS
- engine: có English fallback, raw mode, tone toggle, undo
