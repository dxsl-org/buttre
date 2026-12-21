# Đăng ký SignPath Foundation cho buttre (hướng dẫn nội bộ)

Tài liệu cho người bảo trì. Mã và workflow đã sẵn sàng; còn các bước chỉ người có quyền
owner trên `dxsl-org` làm được. Khi chưa cấu hình xong, `release.yml` vẫn phát hành bản
Windows **chưa ký**, kèm cảnh báo trong log.

## 1. Kiểm tra điều kiện (signpath.org/terms.html)

| Điều kiện | buttre |
|---|---|
| Giấy phép OSI, không dual-license thương mại | GPL-3.0; từ điển Nôm MIT, dữ liệu âm tiết GPL/CC-BY-SA |
| Không có thành phần độc quyền | Không có |
| Đã phát hành ở dạng sẽ ký | MSI và ZIP Hook có trên GitHub Releases |
| Trang tải mô tả chức năng | README.md, mục Tính năng |
| Có cách gỡ cài đặt | Gỡ MSI qua Settings → Apps (ghi trong docs/CODE_SIGNING.md) |
| Không gửi dữ liệu người dùng | Không có mã mạng nào (câu privacy đã có trong CODE_SIGNING.md) |
| Binary có metadata product name/version | `build.rs` → `embed_version_info`: ProductName `buttre`, ProductVersion `X.Y.Z` |
| Build kiểm chứng được, mỗi release duyệt tay | GitHub-hosted runner, job Windows không dùng cache, approval trên SignPath |
| Có uy tín kiểm chứng được | **Cần chuẩn bị** (mục 3) |
| MFA cho mọi thành viên | **Cần bật** (mục 2) |

## 2. Việc làm trước khi nộp

1. Bật **Require two-factor authentication** cho org `dxsl-org`: Settings → Authentication
   security.
2. Đảm bảo mục **Code signing policy** xuất hiện ở trang chủ và trang tải (đã có: README mục
   Cài đặt → link `docs/CODE_SIGNING.md`; release notes cũng có link).
3. Rà lại danh sách vai trò trong `docs/CODE_SIGNING.md` cho đúng người thật.
4. Bật bảo vệ nhánh `main`: bắt buộc PR được review và CI xanh. SignPath yêu cầu mọi thay đổi
   từ người không phải committer đều phải được review.

## 3. Bằng chứng uy tín

SignPath từng từ chối dự án vì thiếu "third-party external mentions". Trước khi nộp, gom các
link bên ngoài nói về buttre: bài báo, blog, diễn đàn (VOZ, Tinh tế, Reddit), danh sách
awesome, số sao/lượt tải GitHub, các distro hoặc tổ chức đang dùng. Dán vào ô mô tả của đơn.

## 4. Nộp đơn

Trang <https://signpath.org/apply.html> → "Apply for Free Code Signing". Nội dung gợi ý:

- **Project name:** buttre
- **Repository:** https://github.com/dxsl-org/buttre
- **Download page:** https://github.com/dxsl-org/buttre/releases
- **License:** GPL-3.0-only
- **Code signing policy:** https://github.com/dxsl-org/buttre/blob/main/docs/CODE_SIGNING.md
- **Build system:** GitHub Actions, GitHub-hosted runners (`.github/workflows/release.yml`)
- **Artifacts:** Windows MSI installer (deep signing: exe + 2 DLL inside) and a portable ZIP
  with one exe
- **Description (English):**

  > buttre is a free, open-source Vietnamese input method for Windows, macOS and Linux, written
  > in Rust. On Windows it is a Text Services Framework text service (a DLL loaded by
  > applications) plus a small helper executable, installed by an MSI. It types Vietnamese
  > (Telex, VNI), Chữ Nôm and the scripts of several Vietnamese ethnic minorities (Cham, Hmong,
  > Khmer, Tai, …). It works fully offline, has no telemetry and no network code. Signing
  > matters because input methods are routinely flagged by antivirus heuristics; a trusted
  > signature lets users install it without security warnings.

## 5. Sau khi được duyệt: cấu hình trên app.signpath.io

1. **Project** slug `buttre`, liên kết repository GitHub. Cài SignPath GitHub App cho repo nếu
   được hướng dẫn.
2. **Artifact configuration** slug `windows-release`: dán nguyên nội dung
   [`.signpath/artifact-configuration.xml`](../.signpath/artifact-configuration.xml).
3. **Signing policy** slug `release-signing`: chứng chỉ của SignPath Foundation, bật
   approval thủ công, trusted build system GitHub.com. Ở mục giới hạn nhánh, release chạy từ
   tag `v*.*.*`: hỏi SignPath cách khai báo tag ref (docs chỉ nói về branch), hoặc để trống.
4. Tạo **CI user** và lấy API token.

## 6. Cấu hình repository GitHub

Settings → Secrets and variables → Actions:

| Loại | Tên | Giá trị |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | API token của CI user |
| Variable | `SIGNPATH_ORGANIZATION_ID` | Organization ID trên SignPath |
| Variable (tùy chọn) | `SIGNPATH_PROJECT_SLUG` | mặc định `buttre` |
| Variable (tùy chọn) | `SIGNPATH_SIGNING_POLICY_SLUG` | mặc định `release-signing` |
| Variable (tùy chọn) | `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG` | mặc định `windows-release` |

Workflow chỉ ký khi có cả `SIGNPATH_API_TOKEN` và `SIGNPATH_ORGANIZATION_ID`.

## 7. Mỗi lần phát hành

1. Push tag `vX.Y.Z[-pre]`. **Phiên bản tag phải trùng `Cargo.toml`**: binary mang version
   của Cargo.toml, còn SignPath so với số lấy từ tag. Lệch thì workflow cảnh báo và SignPath
   từ chối.
2. Job "Build Windows MSI + hook ZIP" dừng ở bước "Sign with SignPath", chờ tối đa 60 phút.
3. Approver vào app.signpath.io → Signing requests → **Approve**.
4. Job tải bản đã ký về, kiểm tra chữ ký MSI rồi đưa lên release. Job "Checksums + build
   provenance" ghi `SHA256SUMS` và attestation cho mọi file.

Nếu SignPath từ chối vì đường dẫn bên trong MSI không khớp, xem log của signing request và
sửa các `<include>` trong artifact configuration ở **cả hai nơi** (repo và SignPath).
