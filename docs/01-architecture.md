# Tài Liệu Kiến Trúc buttre

> Tổng quan kiến trúc đầy đủ của buttre Vietnamese Input Method Engine

**Cập nhật lần cuối**: 2026-07-19 (shorthand-wiring: composition-mode expansion seam for TSF/IBus/Wayland/macOS FFI)
**Phiên bản**: 0.7.7-beta
**Trạng thái**: Core sẵn sàng production, Config window shipped (Win/Linux), Shorthand shipped (hook-multiword + composition-mode TSF/IBus/Wayland/macOS FFI), macOS config DEFERRED

---

## Mục Lục

1. [Tổng Quan Hệ Thống](#tổng-quan-hệ-thống)
2. [Kiến Trúc Crate](#kiến-trúc-crate)
3. [Kiến Trúc Pipeline](#kiến-trúc-pipeline)
4. [Quản Lý State](#quản-lý-state)
5. [Luồng Dữ Liệu](#luồng-dữ-liệu)
6. [Gõ Tắt & Cửa Sổ Cấu Hình](#gõ-tắt--cửa-sổ-cấu-hình)
7. [Tích Hợp Platform](#tích-hợp-platform)
8. [Nguyên Tắc Thiết Kế](#nguyên-tắc-thiết-kế)

---

## Tổng Quan Hệ Thống

buttre là engine bộ gõ tiếng Việt đa nền tảng được viết bằng Rust, được thiết kế cho:
- **Hiệu năng**: Xử lý phím bấm dưới mili-giây
- **Độ chính xác**: Tuân thủ 100% quy tắc chính tả tiếng Việt
- **Linh hoạt**: Hỗ trợ Telex, VNI, VIQR và phương thức nhập Hán Nôm
- **Đa nền tảng**: Windows (TSF), macOS (IMKit), Linux (IBus/Fcitx5)

### Kiến Trúc Cấp Cao

```
┌──────────────────────────────────────────────────────────────────────┐
│                  Tầng UI & Cấu Hình                                  │
│  ┌──────────────────┐         ┌────────────────────────────────┐    │
│  │ buttre-platform  │         │   buttre-config (Slint)        │    │
│  │ (Tray + Tùy chọn)│─────────│   --config: separate process   │    │
│  └─────────┬────────┘         │   Chung|Từ đã học|Gõ tắt|Giới │    │
│            │                  └───────────────────┬────────────┘    │
│            │ File watch + apply via AppState      │                 │
│  ┌─────────┴──────────────┬──────────────────────┴─────┐            │
│  │ settings.toml          │ learning.toml              │ macros.toml │
│  │ (atomic sync)          │ (atomic sync)              │ (atomic)    │
│  └─────────────┬──────────┴────────────┬───────────────┘            │
└────────────────┼───────────────────────┼──────────────────────────────┘
                 │                       │
              ┌──┴───────────────────────┴──────┐
              │  buttre-core (Độc Lập Nền Tảng) │
              │  Keyboard + gõ tắt expand       │
              └─────────────┬────────────────────┘
                            │
    ┌───────────────────────┴───────────────────────┐
    │       buttre-engine (Pipeline)                 │
    │  ┌──────────────────────────────────────────┐ │
    │  │  Pipeline 7 Giai Đoạn (Config-Driven)   │ │
    │  │  Telex | VNI | VIQR | Hán Nôm           │ │
    │  └──────────────────────────────────────────┘ │
    └────────────────┬──────────────────────────────┘
                     │
    ┌────────────────┴────────────────────────────┐
    │      Tầng Platform                          │
    │  ┌──────────┐  ┌──────────┐  ┌──────────┐ │
    │  │Windows   │  │ macOS    │  │ Linux    │ │
    │  │ TSF      │  │ IMKit    │  │ IBus/    │ │
    │  │          │  │ (future) │  │ Fcitx5   │ │
    │  └──────────┘  └──────────┘  └──────────┘ │
    └──────────────────────────────────────────────┘
```

---

## Kiến Trúc Crate

buttre dùng kiến trúc multi-crate workspace để tách biệt các mối quan tâm:

### Các Crate Cốt Lõi

#### 1. `buttre-engine` — Pipeline Xử Lý

**Mục đích**: Pipeline xử lý nhập liệu universal, config-driven

**Vị trí**: `crates/buttre-engine/`

**Trách nhiệm**:
- Cài đặt pipeline xử lý 7 giai đoạn
- Xử lý biến đổi nhập liệu tiếng Việt (aa→â, aw→ă, v.v.)
- Áp dụng và vị trí dấu thanh
- Logic undo/redo
- Tra cứu từ điển (Hán Nôm)
- Tạo action xử lý

**Các Module Chính**:
```
buttre-engine/
├── src/
│   ├── pipeline/
│   │   ├── config.rs          # Cấu hình pipeline
│   │   ├── context.rs         # State typing context
│   │   ├── executor.rs        # Pipeline executor (7 giai đoạn)
│   │   ├── presets.rs         # Preset Telex/VNI/VIQR
│   │   └── stages/
│   │       ├── stage1_normalization.rs
│   │       ├── stage2_gatekeeper.rs
│   │       ├── compose_stage.rs    # Giai đoạn 3: recompute-from-raw
│   │       ├── stage9_orthography.rs
│   │       ├── stage10_learning.rs
│   │       ├── stage11_lookup.rs
│   │       └── stage12_output.rs
│   ├── compose/               # Engine tái tính toán thuần túy
│   │   ├── mod.rs             # Điểm vào compose() + ComposeOpts
│   │   ├── segment.rs         # Phím thô → base + marks + tones
│   │   ├── transform.rs       # Áp dụng dấu phụ âm (có validation)
│   │   ├── assemble.rs        # Đặt dấu thanh lên nhân nguyên âm
│   │   └── fallback.rs        # Phát hiện undo / toggle / English-fallback
│   ├── types.rs               # Kiểu Action
│   └── lib.rs
└── tests/                     # Integration test
```

**Public API**:
```rust
// Tạo pipeline executor
let config = telex_config();
let mut executor = PipelineExecutor::new(config);

// Xử lý phím bấm
let actions = executor.process('a');  // Trả về Vec<Action>
```

---

#### 2. `buttre-core` — Giao Diện Độc Lập Nền Tảng

**Mục đích**: Giao diện keyboard và kiểu action độc lập nền tảng

**Vị trí**: `crates/buttre-core/`

**Trách nhiệm**:
- Định nghĩa giao diện `Keyboard`
- Định nghĩa kiểu action (DoNothing, Commit, Replace, v.v.)
- Bọc `buttre-engine` với API sạch
- Chọn phương thức nhập (Telex/VNI/VIQR/Nôm)

**Các Module Chính**:
```
buttre-core/
├── src/
│   ├── keyboard/
│   │   ├── keyboard.rs        # Struct Keyboard chính
│   │   ├── telex/             # Logic đặc thù Telex
│   │   ├── vni/               # Logic đặc thù VNI
│   │   └── nom/               # Logic Hán Nôm
│   ├── action.rs              # Enum Action
│   └── lib.rs
└── tests/
```

**Public API**:
```rust
use buttre_core::{Keyboard, InputMethod, Action};

// Tạo keyboard
let mut keyboard = Keyboard::new(InputMethod::Telex)?;

// Xử lý phím bấm
let actions = keyboard.process('a')?;

// Xử lý action
for action in actions {
    match action {
        Action::DoNothing => { /* buffer */ }
        Action::Commit(text) => { /* gửi text */ }
        Action::Replace { backspace_count, text } => { /* thay thế */ }
        _ => {}
    }
}
```

---

#### 3. `buttre-platform` — Backend Nền Tảng

**Mục đích**: Cài đặt đặc thù nền tảng (Windows TSF, macOS, Linux)

**Vị trí**: `crates/buttre-platform/`

**Trách nhiệm**:
- Windows: TSF (Text Services Framework) — hoạt động. Đăng ký 1 bàn phím Windows duy nhất (`buttre Vietnamese`), menu chọn kiểu gõ đầy đủ nằm ngay trên icon chế độ cạnh ENG (`GUID_LBI_INPUTMODE`), đồng bộ toàn phiên qua Global Compartment, hỗ trợ chuyển nhanh sang chế độ Hook và tự động thoát Hook khi quay lại bàn phím TSF ([ADR-0006](adr/0006-windows-single-tsf-profile-langbar-menu-and-hook-handover.md))
- Linux: IBus (GNOME/X11) + Wayland-native `zwp_input_method_v2` (sway/Hyprland/KDE) — hoạt động; semantics composition dùng chung qua `shared/engine_bridge.rs`
- macOS: FFI (`ButtreKeyResult`) sẵn sàng; IMKit host đang phát triển
- UI system tray (Linux, Windows bản Hook)
- Quản lý cài đặt

**Các Module Chính**:
```
buttre-platform/
├── src/
│   ├── platforms/
│   │   └── windows/
│   │       └── tsf/
│   │           ├── com.rs                      # Tiện ích COM (DllMain, ref count)
│   │           ├── factory.rs                  # COM class factory
│   │           ├── active_profile.rs           # Kiểm tra/chuyển bàn phím Windows đang kích hoạt
│   │           ├── registration.rs             # Đăng ký 1 profile TSF duy nhất, dọn GUID cũ
│   │           ├── profiles.rs                 # Profile duy nhất `buttre Vietnamese` ({B7447743-…})
│   │           ├── keyboard_setup.rs           # --add-keyboard (thêm + dọn HKCU cũ), --disable-layout-hotkey
│   │           ├── settings_launcher.rs        # Mở `buttre.exe --config` và `--hook` từ menu icon chế độ
│   │           ├── text_ops.rs                 # Thao tác text
│   │           ├── ipc.rs                      # Giao tiếp liên tiến trình
│   │           ├── logging.rs                  # Debug logging
│   │           ├── text_service/
│   │           │   ├── text_service_stub.rs    # ITfTextInputProcessorEx + ITfKeyEventSink
│   │           │   ├── switching.rs            # Ctrl+Shift+Space / 1…9 / F1…F3 + Global Compartments (enabled + method)
│   │           │   ├── langbar.rs              # Icon chế độ cạnh ENG (GUID_LBI_INPUTMODE)
│   │           │   ├── mode_icon.rs            # PNG → HICON cho icon chế độ
│   │           │   ├── mode_menu.rs            # Full menu chuột phải: Bật/Tắt, kiểu gõ, Chế độ Hook, Cấu hình
│   │           │   ├── composition.rs          # State composition
│   │           │   ├── edit_session.rs         # Xử lý edit session
│   │           │   ├── display_attribute.rs    # Thuộc tính hiển thị
│   │           │   ├── candidate_ui.rs         # Cửa sổ candidate
│   │           │   ├── vietnamese_engine.rs    # Xử lý tiếng Việt
│   │           │   └── mod.rs
│   │           └── mod.rs
│   └── lib.rs
└── Cargo.toml
```

**Tích Hợp Platform**:
- **Windows**: Biên dịch thành DLL; MSI/`build-tsf.ps1` đăng ký bằng `buttre.exe --register-tsf` (cùng code với `DllRegisterServer`)
- **macOS**: dylib + FFI cho IMKit host (host đang phát triển)
- **Linux**: binary chạy 2 chế độ — `--ibus` (ibus-daemon spawn) và `--ime` (Wayland-native tự dò, fallback IBus)

---

#### 4. `buttre-config` — Cửa Sổ Cấu Hình (Slint)

**Mục đích**: UI cấu hình native per-platform

**Vị trí**: `crates/buttre-config/`

**Trách nhiệm**:
- Cửa sổ cấu hình riêng quy trình (Slint GPLv3 branch)
- Giao diện native (Fluent trên Windows, Cupertino trên macOS sau này)
- 4 tabs: Chung (settings, autostart, shorthand toggle) / Từ đã học (edit learning.toml) / Gõ tắt (CRUD macros.toml) / Giới thiệu
- Live sync hai chiều via file watchers (settings.toml / learning.toml / macros.toml)
- Nút "Cấu hình…" tray spawn process này via `current_exe() --config`

**Các Module Chính**:
```
buttre-config/
├── src/
│   ├── lib.rs                 # Entry point (run), method discovery
│   ├── learned_adapter.rs     # Adapter đọc/ghi learning.toml
│   ├── macro_adapter.rs       # Adapter đọc/ghi macros.toml
│   └── ui/
│       └── config.slint       # Giao diện Slint (4 tabs)
└── build.rs                   # Slint compile-to-Rust
```

**Đóng gói**: `--config` arg-dispatch là một process RIÊNG (reuse `current_exe()`) vì Slint dùng winit-0.30 còn tray dùng winit-0.29 — hai event loop không thể coexist. One binary, nhưng launch-time dispatch (xem Decision 1 trong plan).

---

#### 5. `buttre-autostart` — Đăng Ký Khởi Động Hệ Thống

**Mục đích**: Per-platform autostart registration

**Vị trí**: `crates/buttre-autostart/`

**Trách nhiệm**:
- Windows: `HKEY_CURRENT_USER\...\Run` registry entry
- Linux: `~/.config/autostart/buttre.desktop` (freedesktop XDG)
- macOS: unsupported-with-reason (IMKit do hệ thống khởi chạy, không có tray process)

Re-applied on every tray launch khi setting on (tay exec heals registration nếu exe di chuyển).

---

#### 6. `buttre-test` — Tiện Ích Kiểm Thử

**Mục đích**: Hạ tầng kiểm thử đa nền tảng

**Vị trí**: `crates/buttre-test/`

**Trách nhiệm**:
- Kiểm thử hàng loạt từ file text
- Benchmark hiệu năng
- Quản lý dữ liệu test

---

## Kiến Trúc Pipeline

### Pipeline Xử Lý 7 Giai Đoạn

Engine dùng **pipeline 7 giai đoạn** để xử lý nhập liệu tiếng Việt.
Đổi mới cốt lõi là **Giai Đoạn 3: Compose** — engine tái tính toán thuần túy từ raw
thay thế các giai đoạn Transform/Tone/Permutation/Reconciliation/Retrofix incremental cũ
bằng một lời gọi hàm deterministic duy nhất.

```
Phím Đầu Vào
    ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 1: CHUẨN HÓA                    │
│ • Chuẩn hóa chữ hoa/thường; đẩy CharInfo  │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 2: GATEKEEPER                   │
│ • temp_english_mode → PassThrough          │
│ • Không phải chữ cái → PassThrough         │
│ • Ngược lại → Continue                     │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 3: COMPOSE  (recompute-from-raw) │
│ Các bước nội bộ (compose/mod.rs):          │
│  1. fallback — phát hiện undo/toggle       │
│  2. segment — base + transforms + tones   │
│  3. transform — áp dụng dấu phụ (gated)  │
│  4. assemble — đặt tone lên nucleus       │
│  5. attestation gate — non-adjacent marks  │
│     phải match attested syllables          │
│  6. English fallback — nếu không phải VN  │
│     (lenient: cụm phụ âm bắt đầu bằng đ    │
│     như "đt"/"đkkd" được GIỮ — chỉ revert  │
│     khi Settings::strict_spelling = true)  │
│ Ghi syllable_buffer; đặt temp_english     │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 4: CHÍNH TẢ                      │
│ • Chuẩn hóa vị trí dấu thanh              │
│ • Áp dụng ToneStyle (Old: óa, New: oá)    │
│ • Chuyển sang NFC                          │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 5: HỌC  (no-op, tương lai)       │
│ • Theo dõi pattern người dùng              │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 6: TRA CỨU                       │
│ • Candidates từ điển Hán Nôm               │
└────────────────┬───────────────────────────┘
                 ↓
┌────────────────────────────────────────────┐
│ Giai Đoạn 7: ĐẦU RA                        │
│ • Diff last_output vs syllable_buffer      │
│ • Phát Replace{backspace_count, text}      │
└────────────────┬───────────────────────────┘
                 ↓
                Action Đầu Ra
```

### Giai Đoạn 3: Compose — Recompute-From-Raw Engine

**Mô đun**: `crates/buttre-engine/src/compose/`

Giai đoạn này là **lõi xử lý của buttre**. Khác với các pipeline tinh chỉnh từng bước, compose **tái tính toán toàn bộ âm tiết từ raw key buffer** trên mỗi phím bấm:

- **Quy trình**: Segment → Transform (validation-gated) → Assemble → **Attestation Gate** → English Fallback
- **Attestation Gate**: Non-adjacent marks (delayed diacritics like Telex 'viete' → 'việt') chỉ được chấp nhận nếu âm tiết cuối cùng là một **từ tiếng Việt có thực** trong bảng attested-syllables. Điều này sửa lỗi `"data"` → `"dât"` (falsepositive) mà không ảnh hưởng đến gõ adjacent/thông thường.

**Bảng Attested Syllables**:
- **Nguồn**: ibus-bamboo vietnamese.cm.dict (GPLv3); 7,642 âm tiết sau khi lọc vowel-less/k-coda
- **Format**: Bitset (~13 KB) tối ưu `(onset_id, nucleus_id, coda_id, tone_id)`
- **File**: `crates/buttre-engine/src/pipeline/attested_data.rs` (generated)
- **Tạo lại**: `cargo run -p buttre-engine --example gen_attested_syllables`
- **Accessors**: `validation::is_attested(text)` (exact tone) + `validation::is_shape_attested(text)` (any tone)

**Trade-off**: Delayed-mark Telex (không tone) không hiển thị dấu live — thay vào đó dấu xuất hiện sau khi gõ tone key. Ví dụ: `viete` → `viete` (literal) + `j` (tone sắc) → `việt`. Đây là cách duy nhất để chặn `data→dât` mà không mở lại lỗi trong VNI/VIQR.

#### Un-Latch Dựa Trên Bằng Chứng (event-sourcing-completion Phase 2)

`temp_english_mode` không còn là latch một chiều — mỗi phím bấm thuộc lớp trigger (tone key hoặc transform trigger) sẽ re-probe `compose(&full_raw)`. Un-latch tự động khi CẢ BỐN điều kiện đúng: probe không tự phân loại là tiếng Anh; text khớp âm tiết đã xác nhận trong bảng; trigger là ký tự cuối cùng trong raw buffer; từ không ở trạng thái vừa hoàn tác. Sửa lỗi như `"vietj"+"e"` → `"việt"` thay vì kẹt `"vietje"`.

#### Word-Boundary Repair (event-sourcing-completion Phase 3)

`compose_closed()` ép buộc khớp CHÍNH XÁC cho mọi lớp trigger tại ranh giới từ (separator/Enter/reset-key), không nới lỏng theo hình dạng. VNI `"nhat6"` hiển thị `"nhât"` khi đang gõ (open) nhưng phục hồi về literal `"nhat6"` tại khóa từ (closed). Áp dụng đồng nhất cho Hook (multiword) và TSF (ConfirmComposition).

#### Coda-k & Nâng Cấp Bảng Âm Vị

Mở rộng coda để bao gồm `"k"` cho các lớp địa danh như Đắk Lắk (`đắk`, `lắk`, `búk`). Làm chặt lớp trigger của attestation gate — chỉ số VNI nới lỏng theo hình dạng; mọi trigger khác đòi hỏi khớp chính xác.

### Kết Quả Giai Đoạn

Mỗi giai đoạn trả về `StageResult`:

```rust
pub enum StageResult {
    Continue,              // Tiếp tục sang giai đoạn tiếp theo
    PassThrough,           // Dừng, gửi input nguyên vẹn
    Output(Vec<Action>),   // Dừng, trả về các action này
}
```

### Cấu Hình Pipeline

Pipeline được **config-driven**, dễ dàng thêm phương thức nhập mới:

```rust
pub struct PipelineConfig {
    pub input_method_type: InputMethodType,
    pub tone_config: ToneConfig,
    pub transform_rules: Vec<TransformRule>,
    pub tone_rules: Vec<ToneRule>,
    pub special_handlers: Vec<SpecialHandler>,
}
```

**Preset Có Sẵn**:
- `telex_config()` — Phương thức nhập Telex
- `vni_config()` — Phương thức nhập VNI
- `viqr_config()` — Phương thức nhập VIQR
- `nom_config()` — Phương thức nhập Hán Nôm

---

## Quản Lý State

### Typing Context

Pipeline duy trì state có thể thay đổi trong `TypingContext`:

```rust
pub struct TypingContext {
    /// Lịch sử nhập thô (cho undo/redo)
    pub raw_buffer: Vec<char>,

    /// Âm tiết đang được xây dựng
    pub current_syllable: Syllable,

    /// Chế độ tiếng Anh fallback (DERIVED từ evidence-based un-latch, không phải latch một chiều)
    pub temp_english_mode: bool,

    /// Biến đổi cuối cùng được áp dụng
    pub last_transformation: Option<TransformRecord>,

    /// Đầu ra cuối cùng (cho cập nhật tăng dần)
    pub last_output: String,

    /// Cấu hình dấu thanh
    pub tone_config: ToneConfig,

    /// Candidates (cho Hán Nôm)
    pub candidates: Vec<Candidate>,

    /// Học tập được bật (từ Settings::learning_enabled)
    pub learning_enabled: bool,

    /// Đang hiển thị candidates từ tra cứu từ điển
    pub showing_candidates: bool,
}
```

### Ví Dụ Tiến Triển State

Gõ "người" (nguwowif):

```
Phím → Raw Buffer   → Âm tiết  → Đầu ra
──────────────────────────────────────────
n   → [n]          → n         → "n"
g   → [ng]         → ng        → "ng"
u   → [ngu]        → ngu       → "ngu"
w   → [nguw]       → ngư       → "ngư"       (u→ư)
o   → [nguwo]      → ngưo      → "ngưo"
w   → [nguwow]     → người     → "người"     (uo→ươ)
i   → [nguwowi]    → người     → "người"
f   → [nguwowif]   → người     → "người"     (dấu thanh)
```

---

## Luồng Dữ Liệu

### Luồng Xử Lý Phím Bấm

```
┌──────────────────────────────────────────────────────────┐
│ 1. Tầng Platform (Windows TSF/macOS/Linux)              │
│    Bắt phím thô từ OS                                    │
└───────────────────────┬──────────────────────────────────┘
                        ↓
┌──────────────────────────────────────────────────────────┐
│ 2. buttre-core::Keyboard                                  │
│    keyboard.process(key) → Vec<Action>                   │
└───────────────────────┬──────────────────────────────────┘
                        ↓
┌──────────────────────────────────────────────────────────┐
│ 3. buttre-engine::PipelineExecutor                        │
│    executor.process(key) → Vec<Action>                   │
│    ┌──────────────────────────────────────────────────┐ │
│    │ Giai đoạn 1 → 2 → ... → 7                       │ │
│    │ (Mỗi giai đoạn trả về Continue/PassThrough/Output)│ │
│    └──────────────────────────────────────────────────┘ │
└───────────────────────┬──────────────────────────────────┘
                        ↓
┌──────────────────────────────────────────────────────────┐
│ 4. Xử Lý Action (về buttre-core)                         │
│    DoNothing | Commit | Replace | UpdateComposition     │
└───────────────────────┬──────────────────────────────────┘
                        ↓
┌──────────────────────────────────────────────────────────┐
│ 5. Tầng Platform                                         │
│    - Replace: Gửi backspace + text                       │
│    - Commit: Gửi text trực tiếp                          │
│    - UpdateComposition: Cập nhật composition string (TSF)│
└──────────────────────────────────────────────────────────┘
```

### Các Kiểu Action

```rust
pub enum Action {
    DoNothing,                              // Không có đầu ra
    Commit(String),                         // Thêm text
    Replace { backspace_count: usize, text: String },  // Thay thế
    UpdateComposition { text: String, cursor: usize }, // Composition TSF
    ConfirmComposition(String),             // Xác nhận composition
    ShowCandidates { candidates: Vec<Candidate>, input: String }, // Hán Nôm
    HideCandidates,                         // Ẩn candidates
}
```

---

## Gõ Tắt & Cửa Sổ Cấu Hình

### Gõ Tắt (Shorthand / Macros)

**Mô-đun**: `crates/buttre-core/src/state/macros.rs` + `Keyboard` (multiword path `expand_macros` + composition path `apply_macro`)

Gõ tắt là một cơ chế RIÊNG BIỆT từ học cá nhân hóa (ADR-0001):
- **Deterministic, user-authored**: Người dùng tạo bảng raw→expansion trong `macros.toml` (ví dụ: `vn = { expand = "Việt Nam" }`)
- **Không bao giờ tự động suy luận**: Khác với learning (overlay từ typing behavior), macros phải viết tay
- **Giữ bất biến record-replay**: Macro chỉ là một raw sequence → text literal, không ảnh hưởng tới learning engine
- **Cơ chế mở rộng dùng chung**: Một `MacroStore::lookup` được thực thi tại hai seam khác nhau — multiword và composition mode

**Tệp cấu hình**: `~/.local/share/buttre/macros.toml` (Linux/Windows), `~/Library/Application Support/buttre/macros.toml` (macOS)

**Định dạng**:
```toml
[macros]
vn = { expand = "Việt Nam", enabled = true }
brb = { expand = "be right back" }    # enabled defaults to true
```

**Chế độ Multiword (Hook) — `Keyboard::expand_macros`** (`crates/buttre-core/src/keyboard/engine.rs`):
- Xảy ra tại tầng `Keyboard` word-boundary layer, **trước** khi gửi text tới platform
- Chỉ nổ trên CLOSED word run — trigger phải khớp CHÍNH XÁC cả từ giữa hai separator (không phát động giữa chừng)
- Case-insensitive lookup (triggers lưu lowercased, matching learning-key convention)
- Terminator-only: expansion xảy ra khi gõ dấu cách / dấu câu, không giữa chừng từ
- Nếu một macro vừa nổ, `Ctrl+Shift+Z` revert về literal raw (reuses toggle-freeze cơ chế) — **chỉ hoạt động trong chế độ này**

**Chế độ Composition (TSF/IBus/Wayland/macOS FFI) — `Keyboard::apply_macro`** (`crates/buttre-core/src/keyboard/engine.rs`):
- Xảy ra tại boundary `ConfirmComposition` + `boundary_repair` (xem `buttre-engine::pipeline::PipelineExecutor`)
- Projection thuần túy trên raw log — lookup đọc từ `MacroStore` mà KHÔNG thay đổi trạng thái
- Chỉ nổ trên CLOSED word run (separator vừa đóng từ, hoặc Enter/nav bypass gọi `boundary_repair` explicitly)
- **Không fire trong English mode** (quyết định thiết kế, mọi platform): chọn method English nghĩa là không có engine/composition nào chạy (Windows: `keyboard = None`; Linux: OS input-source switcher chuyển hẳn khỏi buttre) — seam không có chỗ để tồn tại
- **Known limitation**: `Ctrl+Shift+Z` revert của expansion là no-op trong chế độ composition (`toggle_last_word` chỉ hỗ trợ multiword) — follow-up riêng nếu cần

**Gated by `Settings::shorthand` toggle** (toàn bộ tắt via Tray "Tùy chọn" hoặc Config window tab Chung)

**Tệp quản lý**:
- **Config window** (tab Gõ tắt): CRUD entries + toggle per-entry
- **Tray item**: "Quản lý gõ tắt" (xem/sửa raw file)
- Atomic write + directory watcher (tài xế, tự reload live)
- Per-entry ceiling (tối đa 256 chars expansion) + file ceiling (256 KB)
- Collision safety: autogenerated `trigger-must-match-exactly-at-word-boundary` — không cần conflict-detection UI

### Học cá nhân hóa (Personal Learning)

**Mô-đun**: `crates/buttre-core/src/state/learning.rs` + `Keyboard::collect_pending_learning()` (`crates/buttre-core/src/keyboard/engine.rs`)

Học cá nhân hóa là một cơ chế **tự động, dựa trên hành vi typing** (phân biệt với gõ tắt là user-authored — xem ADR-0001). Hệ thống hai bảng lưu trữ `learning.toml`:
- **user_attested**: âm tiết người dùng gõ trực tiếp (adjacent, không suy diễn) ≥3 lần riêng biệt — engine sau đó loại bỏ cáo hiệu "từ không xác thực" cho nó.
- **prefs**: những hành động ý thức (double-tap undo, toggle từ) trên một chuỗi phím cụ thể — lần typing tiếp theo EXACT sequence ấy sẽ áp dụng lựa chọn người dùng.

**Collection points** (per-model khác nhau):
- **Multiword mode** (Windows Hook, legacy): scroll-out-overflow tại word boundary khi từ vào queue freeze.
- **Composition mode** (TSF, IBus, Wayland-native, macOS FFI): `ConfirmComposition` action dòng chảy — composition vừa chốt từ là thời điểm thu thập.

**Many-writer merge model**: `learning.toml` được ghi bởi tray, từng ứng dụng TSF, và engine Linux process. Mỗi ghi đi qua `LearningStore::write_atomic_merged` — đọc trạng thái on-disk hiện tại trước đó, sáp nhập union thêm vào (additive chỉ — học không lỗi lạc, không bao giờ lùi), rồi atomic-rename. Xem [`learning_writer.rs`](crates/buttre-platform/src/shared/learning_writer.rs) — engine Linux + mỗi TSF host có thread ghi riêng ngoài đường phím, debounce burst snapshots xuống cái cuối cùng, merged-write.

**Toggle `Settings::learning_enabled`**: bật/tắt ngay lập tức, không cần restart, qua file-watch trên mọi backend — engine Linux + tray đều đọc lazy per-keystroke (cùng mô hình như strict/enabled).

---

### Cửa Sổ Cấu Hình (Config Window)

**Mô-đun**: `crates/buttre-config/` (Slint, separate-process)

**Mục đích**: UI sở hữu TOÀN BỘ tính năng cấu hình (ADR-0002: tray chỉ sở hữu method selection).

**Spawnpoint**: Tray item "Cấu hình…" → `std::process::Command::new(current_exe()).arg("--config").spawn()`

**Tại sao process riêng?**
- Slint dùng winit-0.30 API
- Tray dùng winit-0.29 API
- Hai event loop không thể coexist trong cùng process
- Một binary nhưng arg-dispatch tại startup (mirroring `--ibus`/`--ime` logic)

**UI (4 Tabs)**:

| Tab | Nội dung | Ghi |
|-----|---------|-----|
| **Chung (General)** | Kiểu gõ mặc định (dropdown), Tự động khởi động (checkbox), Chế độ xóa lùi (dropdown), Học thông minh (checkbox), Gõ tắt (checkbox) | Settings/autostart direct apply |
| **Từ đã học (Learned)** | Bảng xem/xóa `user_attested` từ learning.toml | Per-row delete button; live reload |
| **Gõ tắt (Macros)** | Bảng CRUD macros.toml entries (trigger / expand / enabled toggle) | Add/edit/delete rows; atomic save |
| **Giới thiệu (About)** | Phiên bản (dynamically read từ `CARGO_PKG_VERSION`), phím tắt, liên kết | Read-only |

**Đồng bộ Tray ↔ Config Window** (file-watch, không IPC):
- Tray chạy directory watchers cho `settings.toml` / `learning.toml` / `macros.toml`
- Config window ghi atomic-write khi nút Lưu
- Tray phát hiện change → re-apply qua AppState (cùng code path như tray UI actions)
- Không cần IPC, no cross-process mutation contention

**Ghi Settings**: Mọi write đi qua `AppState::set_method()` / `set_shorthand()` / v.v., which re-save `Settings` toàn bộ atomic (không có out-of-band `Settings::save` clobbering).

**Single-instance guard**: Nếu user click "Cấu hình…" hai lần, invocation thứ hai exit ngay (no cross-process focus primitive).

**Styling**: Native per-platform (Fluent trên Windows; Cupertino trên macOS sau IMKit release).

**macOS status**: DEFERRED. Win/Linux ship the config window now. macOS edits `macros.toml`/`settings.toml` as raw files until IMKit host + helper `.app` sẵn sàng (Decision 4, plan).

---

## Tích Hợp Platform

### Mô Hình Sở Hữu Kiểu Gõ (ADR-0003, Windows: ADR-0006)

**Trạng thái**: ✅ Đã cài đặt (phase-04)

buttre không sở hữu lựa chọn kiểu gõ ở mọi nơi — quyết định này phụ thuộc **runtime** và **theo từng nền tảng**. Hàm [`method_owner::decide()`](crates/buttre-platform/src/shared/method_owner.rs) probe đường IME (Linux D-Bus probes, macOS giả định, Windows: đã thêm bàn phím buttre nào chưa / cờ `--hook`) và phân nhánh hành vi:

| Nền tảng | Menu của OS | Sở hữu | Tray | Cửa Sổ Cấu Hình |
|---|---|---|---|---|
| Linux IBus | ✅ Mỗi kiểu gõ một input source (Super+Space) + mục "Cấu hình buttre…" | OS | ❌ Không | Menu input source + Settings |
| Linux fcitx5 + addon | ✅ Panel status area | OS | ❌ Không | Settings window |
| macOS IMKit | ✅ Input Source menu | OS | ❌ Không | Settings window |
| Linux Wayland-native | ❌ Không có | buttre | ✅ Có | Tray + Settings |
| Windows TSF (`buttre Vietnamese` đang chọn) | ✅ 1 bàn phím (`Win+Space`) + icon chế độ full menu cạnh ENG | TSF langbar | ❌ Không (dùng icon chế độ) | Menu icon chế độ + Settings |
| Windows Hook (đang ở bàn phím khác như `US` / `--hook` / Portable) | ❌ Không có | buttre | ✅ Có (tự thoát khi quay lại TSF) | Tray + Settings |

**Hệ quả**:

- **Trên nền tảng OS-sở-hữu**: `buttre` lệnh không tham số hiển thị cửa sổ Cấu hình (không tham số mở config), engine chạy dưới daemon của OS (IBus/fcitx5 launcher hoặc IMKit), không tray trong process tray user. Trên IBus và macOS "tắt" là chọn input source khác — engine không đọc `Settings::enabled`; fcitx5 addon vẫn có lệnh tắt riêng trên panel.
- **Trên nền tảng Buttre-sở-hữu**: `buttre` lệnh mở tray trực tiếp; tray sở hữu lựa chọn kiểu gõ (bấm/hotkey nạp `Settings::input_method` và `Settings::enabled`).
- **Flag `--autostart`**: Login launch khác với click. Trên OS-owned, nó thoát im lặng (engine do OS spawn); trên Buttre-owned, nó khởi động tray.
- **IBus**: kiểu gõ suy ra từ tên engine (`buttre` = Telex, `buttre-vni`, `buttre-nom`, `buttre-<stem TOML>`); danh sách engine do `buttre --ibus-engines` sinh lúc ibus-daemon dựng cache.
- **`--doctor`**: In owner + surface để tìm phía máy bị lệch nhau.

Xem chi tiết [docs/adr/0003-per-platform-method-ownership.md](adr/0003-per-platform-method-ownership.md), cho Windows [docs/adr/0006-windows-single-tsf-profile-langbar-menu-and-hook-handover.md](adr/0006-windows-single-tsf-profile-langbar-menu-and-hook-handover.md), cho IBus [docs/adr/0005-linux-ibus-one-engine-per-method.md](adr/0005-linux-ibus-one-engine-per-method.md).

---

### Windows TSF (Text Services Framework)

**Trạng thái**: ✅ Đã cài đặt và hoạt động

**Kiến trúc**:
- COM DLL được đăng ký là Text Input Processor (TIP)
- Cài đặt giao diện `ITfTextInputProcessorEx`
- Cài đặt `ITfKeyEventSink` để bắt phím
- Dùng composition string cho cập nhật tăng dần

**Đăng ký**:
```powershell
# Build DLL
cargo build --release --package buttre-platform

# Đăng ký (yêu cầu Admin)
regsvr32 target/release/buttre_platform.dll
```

**File Chính**:
- `crates/buttre-platform/src/platforms/windows/tsf/text_service/text_service_stub.rs` — Cài đặt ITfTextInputProcessorEx và ITfKeyEventSink
- `crates/buttre-platform/src/platforms/windows/tsf/com.rs` — Điểm vào DllMain và tiện ích COM

---

### macOS IMKit

**Trạng thái**: Đang lên kế hoạch

**Kiến trúc**:
- Bundle framework với Objective-C bridge
- Dùng framework `InputMethodKit`
- Core Rust được bọc bởi wrapper Objective-C

---

### Linux IBus/Wayland

**Trạng thái**: Đã hoàn thành cho IBus + Wayland native (v0.7.10+)

**Kiến trúc**:
- **IBus (GNOME/X11)**: Engine đăng ký với IBus daemon, nhận phím qua D-Bus, trả về composition string; mỗi kiểu gõ (kể cả custom keyboard TOML) là một engine IBus riêng (`ibus_engines.rs`)
- **Wayland native (sway/Hyprland/KDE)**: Backend `zwp_input_method_v2` cho sway/Hyprland, fallback `zwp_input_method_v1` cho KDE Plasma (KWin không hỗ trợ v2)
- **Shared bridge**: `crates/buttre-platform/src/shared/engine_bridge.rs` — xử lý keyboard loading, composition modes; 3-surface method sync (panel ↔ tray ↔ config window) qua `platforms/linux/method_sync.rs`
- **Custom keyboard**: File `~/.local/share/buttre/keyboards/{id}.toml` tải động, constraint: filename lowercase, `metadata.id` nên match stem; trên IBus, TOML thêm sau có input source sau khi dựng lại cache (`ibus write-cache` + `ibus restart`, hoặc đăng nhập lại); tên `config.toml` và `-.toml` reserved (menu-key collision)

---

## Nguyên Tắc Thiết Kế

### 1. **Kiến Trúc Config-Driven**

Tất cả phương thức nhập được định nghĩa qua cấu hình, không hardcode logic:

```rust
// Thêm phương thức nhập mới chỉ là cấu hình
let custom_config = PipelineConfig {
    input_method_type: InputMethodType::Custom,
    transform_rules: vec![
        TransformRule { pattern: "aa", result: "â", ... },
        // ... thêm quy tắc
    ],
    // ...
};
```

### 2. **Zero Unsafe Trong Core**

- `buttre-engine`: 100% Rust an toàn
- `buttre-core`: 100% Rust an toàn
- Unsafe code chỉ trong `buttre-platform` cho FFI (giảm thiểu)

### 3. **Khả Năng Kiểm Thử**

- **Unit test**: Mỗi module có unit test toàn diện
- **Integration test**: 600+ test trong `buttre-engine/tests/`
- **Property-based test**: Fuzzing cho edge case
- **Độ phủ test**: >85%

### 4. **Hiệu Năng**

- **Zero-allocation hot path**: Buffer kích thước cố định
- **Tra cứu O(1)**: Tone map tĩnh, bảng băm
- **Cập nhật tăng dần**: Chỉ gửi phần thay đổi
- **Lazy evaluation**: Trì hoãn các thao tác tốn kém

### 5. **Phát Triển Tăng Dần**

Mỗi giai đoạn có thể được kiểm thử độc lập:

```rust
#[test]
fn test_stage4_transform() {
    let mut ctx = TypingContext::new();
    ctx.raw_buffer = vec!['a', 'a'];

    let result = Stage4Transform.process('a', &mut ctx);

    assert_eq!(ctx.current_syllable.text, "â");
}
```

---

## Tóm Tắt

**Kiến trúc buttre** cung cấp:

✅ **Tách biệt mối quan tâm**: Engine ← Core ← Platform
✅ **Config-Driven**: Dễ thêm phương thức nhập mới
✅ **Khả năng kiểm thử**: Mỗi component được kiểm thử độc lập
✅ **Hiệu năng**: Xử lý dưới ms, zero-allocation hot path
✅ **Đa nền tảng**: Cùng core cho Windows/macOS/Linux
✅ **Bảo trì**: Kiến trúc sạch, ranh giới rõ ràng

**File Chính**:
- `crates/buttre-engine/src/pipeline/executor.rs` — Thực thi pipeline
- `crates/buttre-core/src/keyboard/keyboard.rs` — Giao diện keyboard
- `crates/buttre-platform/src/platforms/windows/tsf/` — Windows TSF
- `docs/PIPELINE_ARCHITECTURE.md` — Tài liệu pipeline chi tiết
- `docs/VIETNAMESE_ACCENT.md` — Quy tắc chính tả tiếng Việt
