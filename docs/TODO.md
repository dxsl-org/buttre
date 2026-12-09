#bug

## Bộ gõ dân tộc (`keyboards/*.toml`) — rà soát 2026-12-09

### P0 — gõ ra sai chữ / không gõ được

- [x] 1. Hmông mất chữ: `hma`→`ha`, `pla`→`pa`, `mlom`→`mom`. `hmong.toml` có luật giữ nguyên (`"hm"="hm"`, `"pl"="pl"`…) mà engine chỉ giữ ký tự đầu của kết quả luật 2 phím (`ComposeOpts::from_config`, `pair_rules`).
- [x] 2. `validate_syllables = false` không được đọc (`Config::to_pipeline_config`) → engine luôn kiểm chính tả tiếng Việt, đẩy âm tiết dân tộc về phím thô (`ewdeh`, `ddak`, `bban` không thành `ĕdeh`, `đak`, `ƀan`).
- [x] 3. Lớp Shift (`transformations_shift`, khoá `S-x`) không được tra ở đâu cả: Khmer mất phụ âm nhóm 2 (គ ទ ព ជ ញ…), dấu ី ូ ែ ៅ, ះ ំ; Chăm mất phụ âm bật hơi và dấu nguyên âm. Phím dấu câu có luật (Khmer `; ' [ ] \`) bị gatekeeper cho đi thẳng. Từ bản địa dài hơn 16 phím bị chuyển thành chữ Latin (giới hạn âm tiết tiếng Việt).
- [x] 4. Chăm Akhar Thrah sai mã Unicode: `m`→MUE (đúng MA U+AA20), `s`→SSA (đúng SA U+AA27), Shift+`p`→PPA (đúng PHA U+AA1C), Shift+`u`→II (đúng U U+AA2D), Shift+`o`→OE (đúng O U+AA2F); 10/14 phụ âm cuối gõ đúp lệch một ô (`nn`→FINAL T…), `jj` không có ký tự tương ứng.

### P1 — thiếu chữ / sai bố cục

- [x] 5. Khmer lệch NiDA (đối chiếu xkb `kh`): `z`/`Z` đảo (đúng ឋ/ឍ), `]`=ឪ, `{`=ឿ, `}`=ឧ, Shift+A=ាំ, Shift+S=ៃ. Thiếu ៊ ។ ៗ ៛ ឥ ឲ ៍ ័ ៏ ុំ ុះ, chữ số ០–៩. → `khmer.toml` sinh lại từ xkb `kh(basic)` (lớp thường + Shift).
  - Giữ phím cách là dấu cách thường (quyết định 2026-12-09). NiDA (xkb `kh`) cho cách = ZWSP, Shift+cách = dấu cách; làm theo cần sửa engine để phím cách vẫn kết thúc từ.
  - [x] Lớp AltGr (Alt phải; Option trên macOS) và Shift+AltGr theo xkb `kh` mức 3/4 — `[transformations_altgr]`, `[transformations_altgr_shift]`; mọi backend (IBus, fcitx5, Wayland v1/v2, TSF, hook, macOS) nhận phím theo vị trí vật lý.
- [x] 6. Tây Nguyên: bỏ `[tones]` (Êđê/Jrai/Bahnar không có thanh điệu). Thêm `bb` ƀ, `cc` č, `nn` ñ; phím dấu trăng `v`: `ev` ĕ, `iv` ĭ, `ov` ŏ, `uv` ŭ, `eev` ê̆, `oov` ô̆, `owv` ơ̆, `uwv` ư̆ (engine hỗ trợ luật ra nguyên âm + dấu kết hợp U+0306). Dấu chỉ ăn khi gõ liền sau chữ (trước đó `ana`→`ân`, `dad`→`đa` khi tắt kiểm chính tả).
- [x] 7. Mường/Tày/Nùng: bỏ `bb`→ƀ (chữ Tây Nguyên, đã có trong `taynguyen.toml`).
- [x] 8. Thái: thêm bộ gõ chữ Thái Việt `tai_viet.toml` theo bố cục "Tai Dam (SIL)" của SIL (Keyman, MIT, 2007): chữ thường = phụ âm thấp, Shift = cao, gõ đúp ra phụ âm bật hơi. `thai.toml` giữ là Telex cho chữ Thái Latinh.
- [x] 9. Chăm Latinh: `ny`→ñ chạy (engine cho nguyên âm không gấp đôi như `y` làm phím biến đổi); thêm `ev` ĕ, `iv` ĭ, `ov` ŏ, `uv` ŭ.
- [x] 10. Chăm Akhar Thrah: viết lại theo Chamkey (Văn Ngọc Sang và cs., IJET 2018) — cặp âm mũi m ꨟ/M ꨠ, n ꨗ/N ꨘ…, phụ âm cuối gõ đúp, dấu nguyên âm Shift+số; bỏ các mã Chamkey đặt ngoài Unicode (U+AA37–AA3D), bổ sung ꨭ ꨯ ꨰ ꨲ và phụ âm giữa (Shift+Y/R/L/W như SIL Eastern Cham). Phím `a` ra ꨀ là đúng: cả Chamkey lẫn SIL đều không gõ âm a đi kèm phụ âm.

### P2

- [x] 11. Không có test nào cho `keyboards/*.toml` → thêm golden test từ mẫu cho từng bộ gõ.
- [x] 12. Hiệu năng: không cần làm — đo bản release 0.5–0.9 µs/phím kể cả từ 800 phím.
