# buttre

**Bộ gõ tiếng Việt mã nguồn mở, viết bằng Rust, chạy trên Windows, macOS và Linux.**

[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-brightgreen.svg)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.9.18--beta-blue.svg)](CHANGELOG.md)
[![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-lightgrey.svg)](#nền-tảng-hỗ-trợ)

buttre gõ Telex, VNI, Chữ Nôm và chữ của nhiều dân tộc thiểu số Việt Nam. Bộ gõ tích hợp
theo cách mỗi hệ điều hành thiết kế cho bộ gõ — Text Services Framework trên Windows,
Input Method Kit trên macOS, IBus/fcitx5/Wayland trên Linux — nên không cần theo dõi bàn
phím toàn hệ thống và hoạt động như một bàn phím có sẵn của máy.

---

## Mục lục

- [Tính năng](#tính-năng)
- [Nền tảng hỗ trợ](#nền-tảng-hỗ-trợ)
- [Cài đặt](#cài-đặt)
- [Sử dụng](#sử-dụng)
  - [Bộ gõ dân tộc](#bộ-gõ-dân-tộc)
- [Build từ mã nguồn](#build-từ-mã-nguồn)
- [Kiến trúc](#kiến-trúc)
- [Tài liệu](#tài-liệu)
- [Đóng góp](#đóng-góp)
- [Hỗ trợ dự án](#hỗ-trợ-dự-án)
- [Giấy phép](#giấy-phép)

---

## Tính năng

**Kiểu gõ**

- **Telex** và **VNI** — mỗi kiểu gõ là một bàn phím / input source riêng của hệ điều hành,
  đổi bằng phím tắt chuẩn của OS (Win+Space, Ctrl+Space trên macOS, Super+Space trên GNOME).
- **Chữ Nôm** — gõ âm Quốc ngữ, chọn chữ Hán Nôm trong cửa sổ ứng viên (Space/Enter chọn chữ
  đang sáng, 1–9 chọn theo số, mũi tên và PgUp/PgDn để chuyển trang).
- **Bàn phím dân tộc** đi kèm: Chăm (Latinh), Chăm Akhar Thrah, Hmông (RPA), Hmông Việt, Khmer,
  La Hủ, Mường/Tày/Nùng, Raglay, Tây Nguyên, Thái (Latinh), Thái Việt (chữ Thái) — xem
  [Bộ gõ dân tộc](#bộ-gõ-dân-tộc).
- **Bàn phím tự định nghĩa** bằng file TOML ([`keyboards/`](keyboards/)) — thả file vào thư
  mục bàn phím là có thêm một kiểu gõ.

**Gõ thông minh**

- Kiểm tra theo cấu trúc âm tiết tiếng Việt: từ tiếng Anh như `windows`, `rows` giữ nguyên.
- Đặt dấu thanh theo quy tắc chính tả, sửa lại khi gõ thêm chữ.
- `Ctrl+Shift+Z` đảo từ vừa gõ giữa bản có dấu và bản nguyên phím.
- Gõ tắt (macro) và học từ người dùng hay sửa, cấu hình trong cửa sổ Cấu hình.
- Ô mật khẩu đi thẳng, không qua bộ gõ.

**Riêng tư**

- Xử lý hoàn toàn trên máy, không gửi dữ liệu đi đâu, không telemetry.
- Cần quyền quản trị một lần khi cài để đăng ký bộ gõ; lúc gõ chạy với quyền người dùng.
- Mã nguồn mở toàn bộ theo GPL-3.0.

---

## Nền tảng hỗ trợ

| Hệ điều hành | Cách tích hợp | Gói cài | Hướng dẫn |
|---|---|---|---|
| **Windows** (x86_64) | 1 bàn phím Windows TSF duy nhất (`buttre Vietnamese`) với full menu chọn kiểu gõ ngay trên icon cạnh ENG, kèm chuyển nhanh sang chế độ *Hook* cho ứng dụng cũ/game | `.msi` (đầy đủ), `.zip` (Portable Hook) | [QUICK-START.md](QUICK-START.md) |
| **macOS** (Apple Silicon và Intel) | Input Method Kit — mỗi kiểu gõ là một input source | `.pkg` (đã ký và notarize) | [MACOS_README.md](MACOS_README.md) |
| **Linux** | IBus, fcitx5 (addon), hoặc Wayland-native `zwp_input_method_v2` (KDE Plasma, sway, Hyprland). buttre tự nhận diện môi trường | `.deb`, `.rpm`, mã nguồn | [LINUX_README.md](LINUX_README.md) |

Trên Linux, buttre đã được kiểm trên Ubuntu (GNOME), Linux Mint (Cinnamon, XFCE), Fedora và
CachyOS (KDE Plasma), sway và Hyprland — với cả IBus lẫn fcitx5. Chi tiết:
[docs/linux-coverage-test-matrix.md](docs/linux-coverage-test-matrix.md).

---

## Cài đặt

Tải bản mới nhất ở trang [Releases](https://github.com/dxsl-org/buttre/releases). Mỗi bản phát
hành có `SHA256SUMS` và chứng thực nguồn gốc build (`gh attestation verify <file> --repo
dxsl-org/buttre`) — xem [Code signing policy](docs/CODE_SIGNING.md).

### Windows

Chạy `buttre-<phiên bản>-windows-x86_64.msi` để cài bản đầy đủ: tự đăng ký và thêm **1 bàn phím
Windows duy nhất (`buttre Vietnamese`)** cùng chế độ Hook dự phòng và phông chữ Nôm **Nom Na
Tong** (**Jigmo** tùy chọn). Chọn `buttre Vietnamese` bằng `Win+Space`, rồi bấm phải vào icon
buttre cạnh chữ **ENG** để đổi Telex / VNI / Chữ Nôm / bàn phím dân tộc hoặc chuyển nhanh sang
chế độ Hook. Khi cài mới hoặc nâng cấp bản TSF, hãy khởi động lại ứng dụng đang mở và Windows
Explorer (Task Manager → Windows Explorer → Restart), hoặc khởi động lại máy để nạp DLL mới.
Máy không có quyền Admin có thể dùng bản Portable `buttre-<phiên bản>-windows-x86_64-hook.zip`.
Xem [QUICK-START.md](QUICK-START.md).

### macOS

Bấm đúp `buttre-<phiên bản>-macos.pkg`, chọn bàn phím và phông chữ Nôm ở nút **Customize**, rồi
thêm input source trong System Settings → Keyboard → Input Sources. Xem
[MACOS_README.md](MACOS_README.md).

### Linux

**Khuyên dùng — cài qua kho APT / RPM đã ký GPG** (tự nhận bản cập nhật qua `apt upgrade` / `dnf upgrade`):

```bash
# Debian, Ubuntu, Linux Mint, Pop!_OS (APT)
curl -fsSL https://dxsl-org.github.io/buttre/buttre-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/buttre-archive-keyring.gpg >/dev/null
echo "deb [arch=amd64 signed-by=/usr/share/keyrings/buttre-archive-keyring.gpg] https://dxsl-org.github.io/buttre/apt stable main" \
  | sudo tee /etc/apt/sources.list.d/buttre.list >/dev/null
sudo apt update && sudo apt install buttre
# Tùy chọn: sudo apt install fcitx5-buttre buttre-fonts-nomnatong

# Fedora / RHEL (DNF)
sudo curl -fsSL https://dxsl-org.github.io/buttre/rpm/buttre.repo -o /etc/yum.repos.d/buttre.repo
sudo dnf install buttre
# Tùy chọn: sudo dnf install buttre-fonts-nomnatong

# openSUSE (Zypper)
sudo zypper addrepo -f https://dxsl-org.github.io/buttre/rpm/buttre.repo
sudo zypper --gpg-auto-import-keys refresh && sudo zypper install buttre
```

Hoặc tải gói `.deb` / `.rpm` trực tiếp từ trang [Releases](https://github.com/dxsl-org/buttre/releases):

```bash
sudo apt install ./buttre-*-linux-x86_64.deb     # Debian, Ubuntu, Linux Mint, Pop!_OS
sudo dnf install ./buttre-*-linux-x86_64.rpm     # Fedora
sudo zypper install ./buttre-*-linux-x86_64.rpm  # openSUSE (đã ký GPG)
```

Phông chữ Nôm (tùy chọn) có sẵn trong kho (`buttre-fonts-nomnatong`, `buttre-fonts-jigmo`) hoặc
tải gói riêng trong trang Releases:
`sudo apt install ./buttre-fonts-nomnatong_*_all.deb` (thêm `buttre-fonts-jigmo_*_all.deb` cho chữ
hiếm); Fedora/openSUSE dùng các file `buttre-fonts-*.noarch.rpm` tương ứng.

Đăng xuất rồi đăng nhập lại, sau đó bật buttre theo desktop đang dùng:

| Desktop | Bật bộ gõ |
|---|---|
| GNOME | Settings → Keyboard → Input Sources → (+) → buttre Telex / VNI / Chữ Nôm |
| Cinnamon | System Settings → Keyboard → Layouts → (+) → buttre |
| KDE Plasma (Wayland) | System Settings → Keyboard → Virtual Keyboard → "buttre (Wayland IME)" |
| XFCE, MATE và desktop dùng IBus khác | `ibus-setup` → Input Method → Add → buttre |
| sway, Hyprland | Thêm `buttre --ime` và `buttre --autostart` vào config compositor |
| COSMIC (Pop!_OS) | `im-config -n none` và autostart `buttre --ime` — xem [LINUX_README.md](LINUX_README.md) |
| Dùng fcitx5 | Cài thêm `fcitx5-buttre-*.deb`, rồi thêm "Buttre" trong `fcitx5-configtool` |

Distro khác (Arch, Void, NixOS, Alpine…) và fcitx5 trên Fedora/openSUSE:
[build từ mã nguồn](docs/linux-build-from-source.md). Hướng dẫn đầy đủ và xử lý sự cố:
[LINUX_README.md](LINUX_README.md). Lệnh `buttre --doctor` in môi trường buttre nhận diện được.

---

## Sử dụng

| Gõ | Telex | VNI |
|---|---|---|
| `việt` | `vieejt` | `viet65` |
| `đường` | `dduowngf` | `d9uong72` |
| `hòa` | `hoaf` | `hoa2` |

- **Chọn kiểu gõ:** trên Windows bấm phải icon buttre cạnh **ENG** hoặc `Ctrl+Shift+1` Telex,
  `Ctrl+Shift+2` VNI, `Ctrl+Shift+3` Chữ Nôm, `Ctrl+Shift+4…9` các bàn phím dân tộc/tùy chỉnh
  (`Win+Space` chỉ để đảo gọn `US ↔ buttre Vietnamese`). Trên macOS / Linux dùng phím đổi bàn
  phím của hệ điều hành (Ctrl+Space, Super+Space…) hoặc menu bộ gõ hệ thống.
- **Bật/tắt nhanh:** `Ctrl+Shift+Space` (hoặc `` Ctrl+Shift+` `` trên Windows) / bấm trái icon
  buttre.
- **Cấu hình:** mở ứng dụng **buttre** từ menu ứng dụng, hoặc menu chuột phải của icon buttre.

Phím tắt chi tiết theo từng hệ điều hành có trong hướng dẫn của nền tảng đó.

### Chữ Nôm

Gõ âm Quốc ngữ bằng Telex rồi chọn chữ trong cửa sổ ứng viên. Có thể bỏ dấu và gõ liền cả cụm từ:
`vietnam` → 越南, `quocngu` → 國語.

**Gợi ý chữ tiếp theo:** sau khi chọn một chữ, buttre hiện ngay những chữ hay đi tiếp theo nó
trong từ điển (chọn 越 thì gợi ý 南 để thành 越南), xếp theo tần suất. Bấm 1–9 để chọn, Space
chọn gợi ý đầu, mũi tên/PageUp/PageDown để lật, Esc để tắt; chọn một gợi ý thì danh sách nối
tiếp cho từ ghép dài hơn. Gõ phím khác (chữ, dấu, Backspace, Enter) thì danh sách tự tắt và phím
đó được xử lý như bình thường. Ở chế độ hook trên Windows, gợi ý hiện ngay trong văn bản và chọn
bằng phím 1–5.

**Phông chữ Nôm (tùy chọn):** bộ cài có thể cài kèm phông để chữ Nôm không hiện thành ô vuông —
**Nom Na Tong** (Hội Bảo tồn Di sản Chữ Nôm, MIT, khuyên dùng, chọn sẵn) và **Jigmo** (CC0, đủ mọi
khối chữ Hán mở rộng B–J, dự phòng chữ hiếm). Windows: nhóm "Phông chữ Nôm" trong trình cài MSI;
macOS: mục Customize của gói `.pkg`; Linux: cài thêm gói `buttre-fonts-nomnatong` và/hoặc
`buttre-fonts-jigmo` (deb/rpm) trong trang Release. Phông được tải từ nguồn gốc lúc build và kiểm
SHA-256, không lưu trong git; build tay chạy `python3 installers/fonts/fetch_fonts.py` trước
(`BUTTRE_FONTS=0` để bỏ).

### Bộ gõ dân tộc

Mỗi bộ gõ dân tộc có sẵn ngay trong danh sách kiểu gõ: trên Windows bấm phải icon buttre cạnh
**ENG** (hoặc `Ctrl+Shift+4…9`); trên macOS chọn ở nút **Customize**; trên Linux thêm "buttre …"
trong danh sách bộ gõ của desktop. Chữ hoa gõ bằng Shift như bình thường, trừ các bộ gõ chữ bản
địa (Khmer, Chăm Akhar Thrah, Thái Việt) — ở đó Shift chọn lớp ký tự thứ hai.

Các bộ gõ chữ Latinh không kiểm tra chính tả tiếng Việt, và dấu chỉ ăn khi gõ **liền sau**
chữ nó sửa: `ana` giữ nguyên, `aan` ra `ân`.

**Tây Nguyên** (Êđê, Bana, Jrai, Koho, Mnông, Xơ-đăng…) — theo cách gõ của bàn phím
Dega mà người Tây Nguyên đang dùng, **không có dấu thanh**
(s/f/r/j là chữ cái: `Bahnar` giữ nguyên).

| Gõ | Ra | Gõ | Ra | Gõ | Ra |
|---|---|---|---|---|---|
| `aa` `ee` `oo` | â ê ô | `ow` | ơ | `uu` (hoặc `uw`) | ư |
| `dd` | đ | `bb` `cc` `nn` | ƀ č ñ | `aw` `ew` | ă ĕ |
| `ax` `ex` `ix` | ă ĕ ĭ | `ox` `ux` `yx` | ŏ ŭ y̆ | `aax` `eex` `oox` | â̆ ê̆ ô̆ |
| `owx` `uux` | ơ̆ ư̆ | `i^` `u^` | î û | `i^x` `u^x` | î̆ û̆ |
| `` a` `` `` e` `` `` o` `` `` u` `` | à è ò ù | `` aa` `` `` ee` `` `` oo` `` | ầ ề ồ | `` ow` `` `` uu` `` | ờ ừ |

Ví dụ: `Exdeh` → Ĕdeh, `ddaxk` → đăk, `bbuon` → ƀuon. Gõ lặp phím dấu để bỏ dấu (`uuu` → uu).
`^` và `` ` `` ở đầu từ hoặc sau phụ âm vẫn là dấu câu.

> Từ 0.9.13-beta: dấu trăng chuyển từ phím `v` sang `x` cho giống Dega (`ev` → `ex`).

**Mường, Tày, Nùng, Dao… (Latinh)** và **Thái (Latinh)** — Telex đầy đủ như tiếng Việt (có dấu
thanh s/f/r/x/j), chỉ khác là không đẩy âm tiết lạ về phím thô: `ddak` → đak, `tayf` → tày.

**Hmông (RPA)** — chữ Latinh thuần, mọi phím giữ nguyên (thanh điệu viết bằng phụ âm cuối:
`hmoob`, `nplooj`, `ntxhais`).

**Hmông Việt (chữ 1961)** — bộ chữ Hmông theo Nghị định 206-CP, đang dạy trong môn Tiếng Mông
ở trường phổ thông. Chữ cái như Quốc ngữ, gõ kiểu Telex: `aa` â, `ee` ê, `oo` ô, `ow` ơ, `uw` ư,
`dd` đ; không có dấu thanh — 8 thanh viết bằng chữ cuối k/l/s/r/v/x/z nên các phím này luôn là
chữ cái. Ví dụ: `Ntowuwr Hmoongz Vieex Nangz` → Ntơưr Hmôngz Viêx Nangz.

**Chăm (Latinh)** — kiểu Telex, không có dấu thanh: `aa` â, `aw` ă, `ow` ơ, `uw` ư, `ny` ñ,
`ev` ĕ, `iv` ĭ, `ov` ŏ, `uv` ŭ. Ví dụ: `nyu` → ñu.

**Khmer (NiDA)** — bố cục chuẩn NiDA của Campuchia (giống bàn phím Khmer của Linux/Windows).
Gõ theo thứ tự chính tả: phụ âm → (`j` ្ + phụ âm chân) → nguyên âm → dấu.

| Phím | Thường | Shift | Phím | Thường | Shift |
|---|---|---|---|---|---|
| `k` | ក | គ | `a` | ា | ាំ |
| `t` | ត | ទ | `i` | ិ | ី |
| `b` | ប | ព | `u` | ុ | ូ |
| `j` | ្ (chân) | ញ | `e` | េ | ែ |
| `h` | ហ | ះ | `o` | ោ | ៅ |
| `m` | ម | ំ | `.` | ។ | ៕ |
| `/` | ៊ | | `1`…`0` | ១…០ | |

Ví dụ: `kjk` → ក្ក. Phím cách là dấu cách thường (NiDA gốc dùng ZWSP).

**AltGr** (Alt phải; Option trên macOS) gõ lớp thứ ba của NiDA, **Shift+AltGr** lớp thứ tư:

| Phím | AltGr | Shift+AltGr | Phím | AltGr | Shift+AltGr |
|---|---|---|---|---|---|
| `k` | ឝ | ᧳ | `e` | ឯ | ᧢ |
| `b` | ឞ | ᧻ | `o` | ឱ | ᧨ |
| `1` | ZWNJ | ៱ | `;` | ៖ | ᧵ |
| `` ` `` | ZWJ | | `'` | ៈ | ᧶ |
| `.` `,` `/` | `.` `,` `/` (Latin) | | `2`…`0` | `@` ៑ `$` € ៙ ៚ `*` `{` `}` | ៲…៹ ៰ |

Shift+AltGr trên hàng chữ ra ký hiệu ngày âm lịch ᧠–᧿, trên hàng số ra chữ số Lek Attak.

**Chăm Akhar Thrah** — theo chuẩn **Chamkey** (Văn Ngọc Sang và cs., ĐH Tây Nguyên). Âm *a*
đi kèm phụ âm không cần gõ; phím `a` ra nguyên âm độc lập ꨀ (đầu từ).

| Gõ | Ra | Gõ | Ra |
|---|---|---|---|
| `k` `K` | ꨆ ꨇ (Shift = bật hơi) | `m` `M` | ꨟ ꨠ (âm mũi ɨ / a; tương tự `n N`, `z Z`, `q Q`) |
| `kk` `tt` `nn` `pp` `rr` `ll` `yy` `cc` `qq` `xx` | phụ âm cuối ꩀ ꩅ ꩆ ꩇ ꩉ ꩊ ꩈ ꩄ ꩂ ꩋ | `.` / Shift+H | ꩌ / ꩍ (cuối m / h) |
| Shift+1 Shift+3 Shift+4 | ꨩ ꨪ ꨫ | Shift+U Shift+O Shift+I Shift+E | ꨭ ꨯ ꨰ ꨲ |
| Shift+Y Shift+R Shift+L Shift+W | phụ âm giữa ꨳ ꨴ ꨵ ꨶ | `,` / Shift+. | ꩝ / ꩞ |

Ví dụ: `aKrr` → ꨀꨇꩉ (akhar), `c.` → ꨌꩌ (cam). Danh sách đầy đủ trong
[`keyboards/cham_akhar_thrah.toml`](keyboards/cham_akhar_thrah.toml).

**Thái Việt (chữ Thái)** — theo bố cục **Tai Dam (SIL)**: chữ thường là phụ âm thấp, Shift là
phụ âm cao. Chữ Thái viết nguyên âm trước phụ âm (ꪵ ꪶ ꪹ ꪻ ꪼ) thì **gõ nguyên âm trước**, đúng
thứ tự nhìn thấy.

| Gõ | Ra | Gõ | Ra |
|---|---|---|---|
| `k` `K` | ꪀ ꪁ | `kk` `cc` `pp` `gg` | ꪂ ꪌ ꪞ ꪆ (Shift đôi: phụ âm cao) |
| `a` `i` `u` `U` | ꪱ ꪲ ꪴ ꪳ | `e` `o` `y` `E` `Y` | ꪵ ꪶ ꪼ ꪹ ꪻ (đứng trước) |
| Shift+A Shift+I Shift+O | ꪰ ꪸ ꪺ | `[` `]` Shift+[ | ꪷ ꪽ ꪾ |
| `r` Shift+R | mai ek ꪿, mai tho ꫁ | Shift+1 Shift+2 | mai nueng ꫀ, mai song ꫂ |
| `rr` | ꪦ (ro) | `x` `q` `w` `j` `z` | ꪄ ꪖ ꪐ ꪤ ꪮ |

Ví dụ: `Hud` → ꪭꪴꪒ, `ETIG` → ꪹꪕꪸꪉ.

**La Hủ (Lahu)** — theo bàn phím **Lahu** của Keyman (Bob Prouty, soạn cùng người gõ chữ La Hủ).
Chữ cái Latinh gõ bình thường; dấu thanh là ký tự đứng sau âm tiết, gõ bằng phím dấu câu:

| Gõ | Ra | Gõ | Ra | Gõ | Ra |
|---|---|---|---|---|---|
| `;` | ˬ (thấp xuống) | `/` | ˍ (rất thấp) | `[` | ꞈ (thấp tắc) |
| Shift+; | ˇ (cao xuống) | Shift+/ | ˉ (cao lên) | Shift+[ | ˆ (cao tắc) |

Dấu câu bị chiếm chỗ gõ bằng phím khác: `\` ra `?`, Shift+\ ra `:`; AltGr (Option trên macOS) + `'`
`;` `/` `\` ra `|` `;` `/` `\`. Ví dụ: `La:hu/` → Laˇhuˍ.

**Raglay (Khánh Hòa)** — theo tài liệu *Vungã Sanãq Raglai* (38 chữ cái, 7 nguyên âm `a e i o ơ u ư`,
3 dấu đặc biệt `~`, `?`, `` ` `` đặt liền sau nguyên âm để hỗ trợ từ đa âm tiết). Các phụ âm `r s j w` và
dấu `?` cuối câu luôn được giữ nguyên (`Awơi`, `sara`, `Jhar`, `ai?`).

| Gõ | Ra | Gõ | Ra | Gõ | Ra |
|---|---|---|---|---|---|
| `dd` | đ | `ow` | ơ | `uw` (hoặc `uu`) | ư |
| `f` hoặc `` ` `` | dấu huyền (`à è ì ò ờ ù ừ`) | `x` hoặc `~` | dấu ngã (`ã ẽ ĩ õ ỡ ũ ữ`) | `z` | dấu hỏi (`ả ẻ ỉ ỏ ở ủ ử`) |

Ví dụ: `Ddowfq` → Đờq, `Dahnozq` → Dahnỏq, `Vhowxn` → Vhỡn, `Huowiq` → Huơiq, `Luwowt` → Lươt.

Chữ Chăm và chữ Thái Việt cần font hỗ trợ, ví dụ **Noto Sans Cham** và **Noto Sans Tai Viet**
(hoặc Tai Heritage Pro của SIL); thiếu font thì chữ hiện thành ô vuông. Có thể sửa hoặc tạo bộ
gõ mới bằng file TOML trong [`keyboards/`](keyboards/).

---

## Build từ mã nguồn

Cần [Rust](https://rustup.rs) stable (1.90 trở lên).

```bash
git clone https://github.com/dxsl-org/buttre.git
cd buttre
cargo build --release -p buttre-platform
```

| Nền tảng | Cài bản build | Tài liệu |
|---|---|---|
| Windows | `scripts\build-tsf.ps1 -Install` (PowerShell quyền Administrator) | [QUICK-START.md](QUICK-START.md) |
| macOS | `bash hosts/macos/build_app.sh <version>` | [MACOS_README.md](MACOS_README.md) |
| Linux | `./scripts/install-linux-auto.sh` (chạy bằng user đang đăng nhập) | [docs/linux-build-from-source.md](docs/linux-build-from-source.md) |

Kiểm tra trước khi gửi thay đổi:

```bash
cargo fmt --all
cargo clippy --all-targets --all-features
cargo test --workspace
```

---

## Kiến trúc

Văn bản hiển thị là một hàm thuần của chuỗi phím đã gõ: mỗi lần nhấn phím, engine tính lại
toàn bộ từ đang gõ từ đầu, nên không có trạng thái ẩn nào làm sai kết quả về sau. Chi tiết:
[docs/PIPELINE_ARCHITECTURE.md](docs/PIPELINE_ARCHITECTURE.md).

| Thành phần | Vai trò |
|---|---|
| [`buttre-engine`](crates/buttre-engine) | Pipeline gõ 7 tầng: biến đổi phím, đặt dấu, kiểm tra âm tiết, Nôm |
| [`buttre-core`](crates/buttre-core) | Bảng kiểu gõ, bàn phím TOML, cấu hình, dữ liệu dùng chung |
| [`buttre-platform`](crates/buttre-platform) | Tích hợp hệ điều hành: TSF và Hook (Windows), IMKit (macOS), IBus và Wayland (Linux), tray |
| [`buttre-config`](crates/buttre-config) | Cửa sổ Cấu hình (Lipos) |
| [`buttre-ffi`](crates/buttre-ffi) | C ABI cho addon fcitx5 |
| [`buttre-autostart`](crates/buttre-autostart) | Tự khởi động cùng hệ điều hành |
| [`addons/fcitx5-buttre`](addons/fcitx5-buttre) | Addon C++ cho fcitx5 |
| [`hosts/macos`](hosts/macos) | Ứng dụng IMKit cho macOS |

Các quyết định kiến trúc quan trọng được ghi trong [docs/adr/](docs/adr/).

---

## Tài liệu

| Tài liệu | Nội dung |
|---|---|
| [QUICK-START.md](QUICK-START.md) | Cài đặt và sử dụng trên Windows |
| [MACOS_README.md](MACOS_README.md) | Build, cài đặt, sử dụng trên macOS |
| [LINUX_README.md](LINUX_README.md) | Cài đặt, cấu hình theo desktop, xử lý sự cố trên Linux |
| [docs/linux-build-from-source.md](docs/linux-build-from-source.md) | Build và cài từ mã nguồn trên mọi distro Linux |
| [docs/PIPELINE_ARCHITECTURE.md](docs/PIPELINE_ARCHITECTURE.md) | Pipeline xử lý phím |
| [docs/01-architecture.md](docs/01-architecture.md) | Kiến trúc hệ thống |
| [docs/02-coding-guide.md](docs/02-coding-guide.md) | Quy ước code |
| [docs/CODE_SIGNING.md](docs/CODE_SIGNING.md) | Code signing policy: ký số, quyền riêng tư, kiểm tra file tải về |
| [CHANGELOG.md](CHANGELOG.md) | Lịch sử thay đổi |

---

## Đóng góp

Mọi đóng góp đều được hoan nghênh: báo lỗi, sửa lỗi, tính năng, tài liệu, bàn phím mới.

1. Đọc [CONTRIBUTING.md](CONTRIBUTING.md) và [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
2. Báo lỗi qua [Issues](https://github.com/dxsl-org/buttre/issues) — ghi hệ điều hành,
   kiểu gõ, chuỗi phím đã gõ, kết quả mong đợi và kết quả thực tế. Trên Linux, đính kèm
   kết quả `buttre --doctor`.
3. Pull request cần qua `cargo fmt`, `cargo clippy` và `cargo test`. Thay đổi quy tắc gõ phải
   là thuật toán tổng quát (không hard-code một từ cụ thể) và được kiểm trên mọi kiểu gõ.

---

## Hỗ trợ dự án

buttre miễn phí và sẽ luôn miễn phí. Nếu buttre hữu ích với bạn:

- ⭐ Star repository để nhiều người biết đến buttre hơn.
- Báo lỗi, đóng góp code, tài liệu hoặc bàn phím mới.
- Ủng hộ qua [Ko-fi](https://ko-fi.com/dxsl_org).

**Dịch vụ cho tổ chức** — đào tạo, hỗ trợ triển khai hàng loạt, tuỳ chỉnh (từ điển chuyên
ngành, bàn phím riêng), cam kết hỗ trợ (SLA): **service@dxsl.org** hoặc **dichvu@dxsl.org**.

---

## Giấy phép

buttre là phần mềm tự do, phát hành theo [GNU General Public License v3.0](LICENSE).
Bạn được dùng cho mọi mục đích — cá nhân, doanh nghiệp, cơ quan nhà nước — được nghiên cứu,
sửa đổi và phân phối lại. Khi phân phối, bản phân phối (kể cả bản sửa đổi) phải giữ GPL-3.0
và kèm mã nguồn.

Từ điển chữ Nôm tổng hợp từ các nguồn mã nguồn mở như [Nôm Na Việt](https://nomnaviet.com)
([rime-nom-viet](https://github.com/nomnaviet/rime-nom-viet), giấy phép MIT —
[licenses/nom-na-viet-rime-nom-viet.MIT.txt](licenses/nom-na-viet-rime-nom-viet.MIT.txt)),
[rime-ime-han-nom-data](https://github.com/miketvo/rime-ime-han-nom-data) (MIT),
[WinVNKey](http://winvnkey.sf.net) (GPL-2.0) và [Unicode Unihan](https://www.unicode.org/charts/unihan.html)
(Unicode-3.0). Xem chi tiết nguồn dữ liệu và danh mục tài nguyên mở rộng tại
[docs/NOM_DICTIONARY_SOURCES.md](docs/NOM_DICTIONARY_SOURCES.md).

© DXSL Team
