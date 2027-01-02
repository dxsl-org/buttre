# buttre — Hướng Dẫn Nhanh (Windows)

## Cài đặt

### Bộ cài MSI (khuyến nghị — đầy đủ TSF + Hook dự phòng)

1. Chạy `buttre-<phiên bản>-windows-x86_64.msi`.
2. Bộ cài tự đăng ký và thêm **duy nhất 1 bàn phím Windows: `buttre Vietnamese`** vào danh sách
   bàn phím (`Win+Space`). (Khi nâng cấp từ bản cũ nhiều bàn phím, bộ cài tự dọn các mục
   `buttre VNI` / `Chữ Nôm`… thừa để `Win+Space` gọn sạch.)
   - **Tắt Ctrl+Shift đổi bàn phím của Windows** chọn sẵn — để `Ctrl+Shift+Space` và
     `Ctrl+Shift+1…9` của buttre không bị Windows giành. `Win+Space` vẫn đổi bàn phím bình
     thường.
   - Nhóm **Phông chữ Nôm** chọn sẵn **Nom Na Tong** (**Jigmo** tùy chọn).
3. **Sau khi cài hoặc nâng cấp:** vì TSF nạp DLL trực tiếp vào từng ứng dụng, các ứng dụng
   đang mở sẵn (Word, trình duyệt, VS Code…) và **Windows Explorer** vẫn giữ bản DLL cũ trong
   bộ nhớ cho tới khi khởi động lại. Hãy **khởi động lại ứng dụng đang mở và khởi động lại
   Explorer** (Task Manager → **Windows Explorer** → **Restart**), hoặc **khởi động lại máy**.

### Bản Portable ZIP (không cần quyền Administrator)

Giải nén `buttre-<phiên bản>-windows-x86_64-hook.zip` và chạy `buttre.exe` — chạy thuần ở chế
độ Hook với icon tray riêng.

### Từ mã nguồn (developer)

```powershell
# PowerShell chạy bằng quyền Administrator
cd <thư mục buttre>
cargo build --release -p buttre-platform
.\scripts\build-tsf.ps1 -Install -NoBuild
```

Sau đó khởi động lại các ứng dụng đang mở và Explorer (hoặc khởi động lại máy) để nạp DLL mới.

## Sử dụng

Chọn bàn phím **`buttre Vietnamese`** bằng `Win+Space`. Icon chế độ của buttre xuất hiện ngay
cạnh chữ **ENG** trên thanh tác vụ (và tự biến mất khi bạn chuyển sang bàn phím khác như **US**).

| Thao tác | Phím / chuột |
|---|---|
| Đổi giữa tiếng Anh thuần (`US`) và `buttre Vietnamese` | `Win+Space` |
| Bật / tắt nhanh ngay trong `buttre Vietnamese` | Bấm trái icon buttre cạnh **ENG**, hoặc `Ctrl+Shift+Space` (`` Ctrl+Shift+` `` để tắt nhanh) |
| Mở menu chọn kiểu gõ đầy đủ | Bấm phải icon buttre cạnh **ENG** (`Chữ Việt ▸ Telex / VNI`, `Chữ Nôm`, bàn phím dân tộc & custom `.toml`) |
| Chọn nhanh kiểu gõ bằng phím | `Ctrl+Shift+1` (hoặc `F1`) Telex, `Ctrl+Shift+2` (`F2`) VNI, `Ctrl+Shift+3` (`F3`) Chữ Nôm, `Ctrl+Shift+4…9` bàn phím dân tộc / tùy chỉnh |
| Mở Cấu hình | Bấm phải icon buttre → **Cấu hình…**, hoặc Start → **buttre - Cấu hình** |
| Đảo từ vừa gõ (nguyên văn ⇄ có dấu) | `Ctrl+Shift+Z` |

Mọi thay đổi kiểu gõ và bật/tắt đồng bộ tức thì giữa tất cả các ứng dụng đang mở. Bàn phím tùy
chỉnh (`.toml`) thả vào thư mục `keyboards` dùng được ngay, không cần quyền Admin.

Gõ thử: `vieejt` → `việt`, `hoaf` → `hoà`; VNI `vie65t` → `việt`; Chữ Nôm `troi` rồi
`1`…`9` để chọn chữ.

## Chế độ Hook (ứng dụng cũ / game không hỗ trợ TSF)

Một số ứng dụng (game, phần mềm cũ) không nhận bộ gõ TSF. Bạn có thể chuyển sang chế độ Hook
theo một trong 3 cách:

1. Bấm phải icon buttre cạnh **ENG** → **Chuyển sang chế độ Hook (app cũ/game)** (tự chuyển
   bàn phím Windows sang `US` và bật tray Hook với cùng kiểu gõ).
2. Mở Start Menu → **buttre - Chế độ Hook** (hoặc chạy `buttre --hook`).
3. Bấm `Win+Space` chuyển sang bàn phím **US** (icon TSF biến mất), rồi mở **buttre** từ Start
   Menu.

Khi đang chạy Hook mà bạn bấm `Win+Space` quay lại bàn phím **`buttre Vietnamese`**, Hook sẽ tự
động gỡ hook và **thoát hẳn** để nhường hoàn toàn cho TSF (không bao giờ có 2 icon trùng nhau).

## Kiểm tra / sự cố

```powershell
.\scripts\check-tsf-status.ps1
```

Báo bàn phím `buttre Vietnamese` đã đăng ký, đã thêm, có đang kích hoạt không và hotkey
`Ctrl+Shift` của Windows có còn bật không.
