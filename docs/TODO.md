#bug

## Bộ gõ dân tộc (`keyboards/*.toml`) — rà soát 2026-12-09

### P0 — gõ ra sai chữ / không gõ được

- [x] 1. Hmông mất chữ: `hma`→`ha`, `pla`→`pa`, `mlom`→`mom`. `hmong.toml` có luật giữ nguyên (`"hm"="hm"`, `"pl"="pl"`…) mà engine chỉ giữ ký tự đầu của kết quả luật 2 phím (`ComposeOpts::from_config`, `pair_rules`).
- [x] 2. `validate_syllables = false` không được đọc (`Config::to_pipeline_config`) → engine luôn kiểm chính tả tiếng Việt, đẩy âm tiết dân tộc về phím thô (`ewdeh`, `ddak`, `bban` không thành `ĕdeh`, `đak`, `ƀan`).
- [x] 3. Lớp Shift (`transformations_shift`, khoá `S-x`) không được tra ở đâu cả: Khmer mất phụ âm nhóm 2 (គ ទ ព ជ ញ…), dấu ី ូ ែ ៅ, ះ ំ; Chăm mất phụ âm bật hơi và dấu nguyên âm. Phím dấu câu có luật (Khmer `; ' [ ] \`) bị gatekeeper cho đi thẳng. Từ bản địa dài hơn 16 phím bị chuyển thành chữ Latin (giới hạn âm tiết tiếng Việt).
- [x] 4. Chăm Akhar Thrah sai mã Unicode: `m`→MUE (đúng MA U+AA20), `s`→SSA (đúng SA U+AA27), Shift+`p`→PPA (đúng PHA U+AA1C), Shift+`u`→II (đúng U U+AA2D), Shift+`o`→OE (đúng O U+AA2F); 10/14 phụ âm cuối gõ đúp lệch một ô (`nn`→FINAL T…), `jj` không có ký tự tương ứng.

### P1 — thiếu chữ / sai bố cục

- [ ] 5. Khmer lệch NiDA (đối chiếu xkb `kh`): `z`/`Z` đảo (đúng ឋ/ឍ), `]`=ឪ, `{`=ឿ, `}`=ឧ, Shift+A=ាំ, Shift+S=ៃ. Thiếu ៊ ។ ៗ ៛ ឥ ឲ ៍ ័ ៏ ុំ ុះ, chữ số ០–៩, ZWSP tách từ.
- [ ] 6. Tây Nguyên: ~~phím thanh Telex nuốt phụ âm cuối~~ — đã bỏ `[tones]` (Êđê/Jrai/Bahnar không có thanh điệu; `kar`, `Bahnar` giữ nguyên). Còn thiếu ƀ č ñ ĭ ŏ ŭ và ê̆ ô̆ ơ̆ ư̆ (dấu trăng kết hợp U+0306) — cần chọn phím dấu trăng.
- [ ] 7. Mường/Tày/Nùng: ƀ là chữ Tây Nguyên, không phải Tày–Nùng → chuyển sang `taynguyen.toml`.
- [ ] 8. Thái: `thai.toml` chỉ là bản sao Telex; chưa có bộ gõ chữ Thái Việt (Tai Viet U+AA80–AADF, thứ tự hiển thị).
- [ ] 9. Chăm Latinh: `ny`→ñ không bao giờ chạy; thiếu ĕ ĭ ŏ ŭ.
- [ ] 10. Chăm Akhar Thrah (cần người bản ngữ duyệt): `a` sau phụ âm chèn nguyên âm độc lập ꨀ (`kak`→ꨆꨀꨆ) thay vì âm a sẵn có/dấu ꨩ; thiếu ꨰ ꨱ ꨲ, phụ âm giữa U+AA33–AA36, dấu câu ꩜ ꩝ ꩞ ꩟.

### P2

- [x] 11. Không có test nào cho `keyboards/*.toml` → thêm golden test từ mẫu cho từng bộ gõ.
- [ ] 12. Hiệu năng: không cần làm — đo bản release 0.5–0.9 µs/phím kể cả từ 800 phím.
