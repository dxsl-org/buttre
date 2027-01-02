# Nguồn Dữ Liệu Từ Điển Chữ Nôm (`buttre_nom.db`)

> Tài liệu mô tả các nguồn dữ liệu chữ Hán-Nôm đã tích hợp trong `buttre_nom.db`, cách tự biên dịch lại cơ sở dữ liệu, và danh mục các nguồn có bản quyền / hạn chế phân phối để người dùng tự tra cứu hoặc mở rộng cục bộ khi cần.

**Cập nhật lần cuối**: 2026-12-25

---

## Khi Nào Nên Đọc

- Khi muốn biết độ phủ chữ Nôm và nguồn gốc/giấy phép dữ liệu trong `buttre_nom.db`
- Khi cần tra cứu hoặc tự nạp thêm chữ Nôm cổ, thuật ngữ chuyên ngành (Phật học, văn bia, cổ tịch) hoặc chữ vùng PUA cho mục đích nghiên cứu cá nhân
- Khi bảo trì hoặc cập nhật script tạo từ điển [scripts/build_nom_db.py](../scripts/build_nom_db.py)

---

## 1. Tổng Quan `buttre_nom.db`

`buttre` phát hành theo giấy phép **GNU GPL-3.0** (cho phép sử dụng tự do cho cả cá nhân, tổ chức và mục đích thương mại). Vì vậy, tệp [buttre_nom.db](../buttre_nom.db) đóng gói sẵn chỉ tổng hợp từ các nguồn **mã nguồn mở tương thích GPL-3.0** và chỉ chứa **mã điểm Unicode chuẩn (NFC)** để đảm bảo văn bản trao đổi được giữa mọi hệ điều hành và ứng dụng.

### Thống kê hiện tại

- **Tổng số mục**: **104.285** (~22,1 MB)
- **Mục 1 âm tiết**: **30.786** (gồm **30.337** chữ đơn mã điểm chuẩn + **449** chuỗi có Ideographic Variation Selector hoặc dấu cá/nháy `U+16FF0`/`U+16FF1`)
- **Từ ghép (≥ 2 âm tiết)**: **73.499** (hỗ trợ cả gợi ý từ tiếp theo và tìm ghép không dấu như `vietnam` → `越南`)

### Phân bố chữ đơn theo khối Unicode

| Khối Unicode | Khoảng mã điểm | Số chữ đơn |
|---|---|---:|
| CJK Unified Ideographs (BMP) | `U+4E00`–`U+9FFF` | 17.242 |
| CJK Extension A | `U+3400`–`U+4DBF` | 2.365 |
| CJK Extension B | `U+20000`–`U+2A6DF` | 6.733 |
| CJK Extension C | `U+2A700`–`U+2B73F` | 866 |
| CJK Extension D | `U+2B740`–`U+2B81F` | 14 |
| CJK Extension E | `U+2B820`–`U+2CEAF` | 1.136 |
| CJK Extension F | `U+2CEB0`–`U+2EBEF` | 171 |
| CJK Extension G | `U+30000`–`U+3134F` | 83 |
| CJK Extension H | `U+31350`–`U+323AF` | 760 |
| CJK Extension I | `U+2EBF0`–`U+2EE5F` | 2 |
| CJK Extension J (Unicode 17.0) | `U+323B0`–`U+3347F` | 953 |
| Bộ thủ, `〇` (`U+3007`), tương thích chuẩn | `U+2E80`–`U+2FDF`, `U+3007`, `U+FA0E`… | 12 |

---

## 2. Các Nguồn Mã Nguồn Mở Đã Tích Hợp

Script [scripts/build_nom_db.py](../scripts/build_nom_db.py) gộp dữ liệu theo tầng ưu tiên (`freq`) để các chữ thông dụng luôn xếp trên chữ hiếm:

| Tầng | Nguồn | Giấy phép | Tệp trong `.reference/` | Vai trò |
|---|---|---|---|---|
| 1 | [rime-ime-han-nom-data](https://github.com/miketvo/rime-ime-han-nom-data) | MIT | `rime-han-nom-data/raw-data/standard-list.csv`, `combined-list.csv` | Danh mục chữ đơn & từ ghép cốt lõi theo tần suất |
| 2 | [Weasel_HanNom_Keyboard](https://github.com/Liu2k5/Weasel_HanNom_Keyboard) | Cộng đồng | `weasel-hannom-keyboard/newhannom.dict.yaml` | Khai thác cụm từ ghép Nôm thuần Việt từ chú thích `ⓥ` |
| 3 | [WinVNKey](http://winvnkey.sf.net) (TriChlor Software Group) | GPL-2.0 | `hannom-dictionaries/TuPhuc-HanQNgu-LST.txt` | Từ ghép Hán-Việt cơ bản |
| 4 | [Nôm Na Việt (`rime-nom-viet`)](https://github.com/nomnaviet/rime-nom-viet) | MIT ([giấy phép](../licenses/nom-na-viet-rime-nom-viet.MIT.txt)) | `rime-nom-viet/nom_viet.dict.yaml` | Chữ đơn tới Ext H/J, IVS, dấu cá/nháy, từ ghép & bổ sung âm đọc |
| 5 | `rime-ime-han-nom-data` (bản mở rộng) | MIT | `rime-han-nom-data/hannom-telex.dict.yaml` | Bổ sung chữ hiếm Ext C/G/H và biến thể IVS |
| 6 | WinVNKey Hán-Nôm (chữ hiếm & từ phức) | GPL-2.0 | `hannom-dictionaries/All-Nom-Viet.txt`, `All-Han-Viet.txt`, `TuPhuc-HanViet-DTK.txt` | Bổ sung chữ Nôm/Hán-Việt hiếm (BMP, Ext A, Ext B) và từ ghép Hán-Việt |
| 7 | [Unicode Unihan Database](https://www.unicode.org/Public/UCD/latest/ucd/Unihan.zip) | Unicode-3.0 | `unihan/Unihan_Readings.txt` (`kVietnamese`) | Bổ sung và đối chiếu âm đọc tiếng Việt chính thức của Unicode |

### Biên dịch lại `buttre_nom.db`

Đặt các thư mục tham chiếu vào `.reference/` ở gốc kho mã nguồn rồi chạy:

```bash
python scripts/build_nom_db.py
cargo test --package buttre-engine --test nom_db_integrity
cargo test --package buttre-core --test nom_next_word_tests
```

---

## 3. Các Nguồn Có Bản Quyền / Hạn Chế Phân Phối (Người Dùng Tự Khai Thác)

Các nguồn dưới đây chứa nhiều chữ Nôm cổ, dị thể địa phương, văn khắc, hoặc thuật ngữ chuyên ngành quý giá, nhưng **có bản quyền, cấm phân phối lại hàng loạt, hoặc giới hạn phi thương mại**, nên **không được đóng gói** trong `buttre_nom.db`. Người dùng nghiên cứu có thể tự tra cứu trực tiếp hoặc tự chuyển đổi để dùng cục bộ theo đúng điều khoản của từng chủ sở hữu.

### A. Từ điển học thuật & cơ quan nghiên cứu

| Nguồn | Tác giả / Đơn vị | Địa chỉ tham khảo | Nội dung nổi bật & lưu ý bản quyền |
|---|---|---|---|
| **Từ điển chữ Nôm dẫn giải** | GS. Nguyễn Quang Hồng (NXB Khoa học Xã hội) | Bản in & tra cứu học thuật | Giải nghĩa chi tiết cấu tạo, âm đọc cổ và trích dẫn văn bản Nôm; có bản quyền xuất bản. |
| **Đại tự điển chữ Nôm** | Vũ Văn Kính (NXB Văn nghệ TP.HCM) | Bản in | Tập hợp lớn các chữ Nôm và dị thể nhiều thời kỳ; có bản quyền tác giả/NXB. |
| **Từ điển chữ Nôm trích dẫn** | Viện Việt Học (Institute of Vietnamese Studies) | `viethoc.com` | Tra cứu chữ Nôm kèm trích dẫn nguyên văn tác phẩm cổ; có bản quyền. |
| **Viện Nghiên cứu Hán Nôm** | Viện Hàn lâm KHXH Việt Nam | `hannom.org.vn` | Thư mục sách Hán-Nôm, thác bản và dữ liệu nghiên cứu chuyên sâu. |
| **Dự án Vietnamica** | EPHE / EFEO / Viện Nghiên cứu Hán Nôm | `vietnamica.online` | Kho số hóa hàng chục ngàn thác bản văn bia Việt Nam (thế kỷ XVI–XX), chứa nhiều chữ Nôm cổ/dị thể trong văn khắc; tuân thủ điều khoản nghiên cứu học thuật của dự án. |

### B. Nền tảng trực tuyến & kho dữ liệu hạn chế tái phân phối

| Nguồn | Địa chỉ | Giấy phép / Điều khoản | Nội dung đáng chú ý |
|---|---|---|---|
| **Vietnamese Nôm Preservation Foundation (VNPF)** | `nomfoundation.org`, `chunom.org` | Xem công khai / giáo dục phi thương mại; không cấp phép thu thập hàng loạt hay tái phân phối lại | *Nôm Lookup Tool*, kho văn bản cổ (Truyện Kiều, Lục Vân Tiên…), bảng ánh xạ PUA của bộ font **NomNaTong**. |
| **Ủy ban Phục sinh Hán Nôm Việt Nam** | `hannom-rcv.org` | Chỉ dùng cho nghiên cứu & giáo dục phi thương mại (cấm thương mại) | *Bảng chữ Hán Nôm chuẩn thường dùng*, *Công cụ Tra cứu Chữ Hán Nôm Chuẩn*, gói dữ liệu Weasel Hán Nôm gốc (chú thích ngữ cảnh chi tiết). |
| **Digital Dictionary of Buddhism (DDB)** | `buddhism-dict.net` | Có bản quyền (Charles Muller & cộng tác viên DDB) | Chỉ mục phát âm Phật học Việt-Hán (`read-vi.html`, ~28.908 thuật ngữ Phật học Hán-Việt). Rất hữu ích cho người dịch kinh sách Phật giáo tự nạp cục bộ. |
| **Thi Viện — Từ điển Hán Nôm** | `hvdic.thivien.net` | Bản quyền nội dung trang web | Tra cứu Hán-Việt, Nôm, bộ thủ, dị thể và ví dụ thơ văn. |
| **Nôm Na Việt (nền tảng web)** | `nomnaviet.com` | Dữ liệu web/giải nghĩa thuộc nền tảng (khác với phần xuất RIME giấy phép MIT) | Từ điển tra cứu toàn diện, phân tích cấu tạo chữ, dị thể và nguồn gốc chữ Nôm. |
| **Hanosoft** | Lưu truyền cộng đồng (`hanosoft.mdb`) | Phần mềm miễn phí nguồn đóng (freeware) | Cơ sở dữ liệu MS Access tích hợp từ điển Hán-Nôm cổ điển. |

### C. Chữ Nôm siêu hiếm ngoài phạm vi bản phát hành chuẩn

#### 1. Vùng Private Use Area — PUA (`U+F0000…`)

- Trong [rime-nom-viet](https://github.com/nomnaviet/rime-nom-viet) (`nom_viet.dict.yaml`) hiện còn **1.038 chữ Nôm siêu hiếm** nằm trong vùng mã riêng PUA của font **NomNaTong** vì chưa được mã hóa vào Unicode chuẩn (và chưa có ánh xạ IVS / dấu cá-nháy chính thức).
- `buttre_nom.db` **cố ý loại bỏ ký tự PUA** (được bảo vệ bởi kiểm thử [nom_db_integrity.rs](../crates/buttre-engine/tests/nom_db_integrity.rs)) vì văn bản dùng mã PUA sẽ hiển thị thành ô vuông `□` hoặc sai chữ trên mọi máy không cài đúng phiên bản font đó.
- **Nếu bạn cần gõ chữ PUA cho nghiên cứu chuyên sâu**:
  1. Cài font **NomNaTong** phiên bản mới nhất (giấy phép MIT, phát hành bởi VNPF).
  2. Tải `nom_viet.dict.yaml` từ `nomnaviet/rime-nom-viet` và tự biên dịch một bản `buttre_nom.db` cục bộ (nới điều kiện lọc PUA trong bản sao cá nhân của [scripts/nom_rime_import.py](../scripts/nom_rime_import.py)), hoặc dùng trực tiếp bộ gõ RIME với schema `nom_viet`.

#### 2. Các mã điểm `kIRG_VSource` trong Unicode chưa có âm đọc công khai

- Tính đến **Unicode 18.0**, thuộc tính `kIRG_VSource` trong `Unihan_IRGSources.txt` ghi nhận **14.276** chữ có nguồn gốc từ hồ sơ Việt Nam nộp lên ISO/IRG (`V0`, `V1`, `V2`, `V3`, `V4`, `VN-*`).
- `buttre_nom.db` hiện đã phủ **13.587 / 14.276** chữ (~95,2%). Còn lại khoảng **689** mã điểm (chủ yếu ở CJK Ext B: 437, Ext H: 211, Ext J: 58) đã có mã Unicode chính thức nhưng chưa có âm đọc trong Unihan `kVietnamese` hay các từ điển mã nguồn mở.
- Người nghiên cứu có thể tải [Unihan.zip](https://www.unicode.org/Public/UCD/latest/ucd/Unihan.zip), lọc các dòng `kIRG_VSource` trong `Unihan_IRGSources.txt` và đối chiếu mã nguồn (`V0-xxxx`, `VN-xxxxx`…) với hồ sơ IRG Working Set hoặc *Từ điển chữ Nôm trích dẫn* / *VNPF* để tra âm đọc gốc.

---

## 4. Tự Mở Rộng `buttre_nom.db` Cục Bộ Cho Cá Nhân

Nếu bạn đã trích xuất dữ liệu hợp pháp từ một nguồn bên ngoài cho mục đích cá nhân, bạn có thể chèn trực tiếp vào bản sao `buttre_nom.db` trên máy của mình.

### Cấu trúc bảng SQLite

```sql
-- Bảng chính (schema chi tiết: crates/buttre-core/src/keyboard/nom/schema.sql)
-- char     : chuỗi chữ Hán-Nôm đã chuẩn hóa Unicode NFC (duy nhất)
-- keywords : từ khóa tìm kiếm (có dấu + không dấu, cách nhau bởi dấu cách)
-- meaning  : âm đọc chính hiển thị trong bảng gợi ý, vd: "người" hoặc "việt nam"
-- freq     : độ ưu tiên xếp hạng (chữ đơn hiếm nên đặt < 5000; từ ghép hiếm nên đặt < 1200)
-- metadata : chuỗi JSON hợp lệ, vd: {"u": "U+2029B", "type": "custom"}

INSERT INTO nom_data (char, keywords, meaning, freq, metadata)
VALUES ('𠊛', 'người nguoi', 'người', 4000, '{"u":"U+2029B","type":"custom"}');

-- Bắt buộc đồng bộ lại chỉ mục tìm kiếm toàn văn FTS5 nếu tắt trigger hoặc chèn hàng loạt:
INSERT INTO nom_fts(nom_fts) VALUES('rebuild');
```

> **Lưu ý**:
> - Luôn chuẩn hóa **Unicode NFC** cho cả `char`, `meaning` và `keywords`.
> - Không chèn ký tự điều khiển, BOM (`U+FEFF`) hay khoảng trắng vào cột `char`.
> - Đặt `freq` thấp hơn ngưỡng chữ thông dụng (`< 5000` cho chữ đơn, `< 1200` cho từ ghép) để không làm xáo trộn thứ tự gợi ý hàng ngày.

### Vị trí `buttre` nạp `buttre_nom.db`

- **Windows**: cùng thư mục cài đặt `buttre` (hoặc `%LOCALAPPDATA%\buttre\buttre_nom.db` tùy bản dựng)
- **Linux**: `/usr/share/buttre/buttre_nom.db` (hoặc thư mục dữ liệu người dùng `~/.local/share/buttre/buttre_nom.db`)
- **macOS**: trong bundle ứng dụng hoặc thư mục dữ liệu người dùng `~/Library/Application Support/buttre/buttre_nom.db`

---

## 5. Font Khuyến Nghị Để Hiển Thị Chữ Nôm Hiếm

Các khối mở rộng mới (đặc biệt **CJK Ext G, H, J**, dấu đọc chữ Nôm `U+16FF0`/`U+16FF1` và biến thể **IVS**) thường chưa có trong font mặc định của hệ điều hành. Nên cài thêm một hoặc nhiều font sau:

- **NomNaTong** (≥ 5.15, giấy phép MIT) — phủ tốt chữ Nôm chuẩn tới CJK Ext H/J, dấu cá/nháy và IVS.
- **Han-Nom A / Han-Nom B** — phổ biến cho chữ Nôm BMP và Ext B.
- **BabelStone Han** / **Jigmo** / **Plangothic** — phủ rộng các khối CJK Extension A–J.
