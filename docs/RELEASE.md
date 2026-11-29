# Phát hành

1. Chọn phiên bản theo SemVer `MAJOR.MINOR.PATCH`. Sửa lỗi và cập nhật nhỏ tăng **PATCH** (ví dụ `0.0.5` → `0.0.6`); tính năng tương thích mới tăng **MINOR**; chỉ thay đổi phá vỡ tương thích mới tăng **MAJOR**. Không cần tăng major cho mỗi bản phát hành.
2. Đồng bộ version trong mã nguồn: `cd apps/desktop && npm run version:set -- X.Y.Z` (xem phần "Quản lý version" bên dưới). CI có job `version` chặn khi các nơi khai báo lệch nhau.
3. Chạy workflow **Release** trong GitHub Actions và nhận `vX.Y.Z`. Workflow gọi lại `scripts/version.mjs` để đồng bộ trước khi build rồi kiểm tra lại. Hoặc đẩy tag tương ứng sau khi cập nhật các file phiên bản.
4. Workflow `release.yml` build bộ cài NSIS, tạo release **công khai ngay** kèm `SHA256SUMS.txt`, rồi in danh sách tệp đã tải lên (step "Verify assets").
5. Tải về, kiểm tra SHA256 (`Get-FileHash`) và cài thử trên Windows. Bản cài **chưa ký số** nên SmartScreen sẽ cảnh báo.

`package-lock.json` và `Cargo.lock` đã được commit nên CI dùng `npm ci` và phiên bản crate cố định. Bộ cài dùng `icons/icon.ico` (khai báo trong `bundle.icon`); muốn có icon nhiều kích thước thì thêm PNG và cập nhật danh sách.

## Quản lý version

Version được khai báo ở **6 chỗ**, tất cả phải bằng nhau:

| Tệp | Trường | Vai trò |
|---|---|---|
| `apps/desktop/src-tauri/Cargo.toml` | `[package].version` | **nguồn chuẩn** — Rust đọc qua `CARGO_PKG_VERSION` |
| `apps/desktop/src-tauri/Cargo.lock` | `bytwina-browser.version` | khoá crate cục bộ |
| `apps/desktop/src-tauri/tauri.conf.json` | `version` | tên bộ cài + phiên bản Windows |
| `apps/desktop/package.json` | `version` | metadata npm |
| `apps/desktop/package-lock.json` | `version` | metadata npm (gốc) |
| `apps/desktop/package-lock.json` | `packages[""].version` | metadata npm (gói gốc) |

Script `apps/desktop/scripts/version.mjs` là nơi duy nhất được sửa trực tiếp:

```bash
cd apps/desktop
npm run version:show              # in bảng version hiện tại
npm run version:check             # exit 1 nếu lệch (CI chạy lệnh này)
npm run version:set -- 0.0.2      # ghi đồng bộ cả 6 chỗ
npm run version:bump -- patch     # tăng version rồi ghi đồng bộ
```

Quy tắc bắt buộc của script (vì Cargo/Tauri dùng `semver::Version`):

- Định dạng SemVer 2.0.0: `X.Y.Z` hoặc `X.Y.Z-<prerelease>`.
- **Không** dùng build metadata (`+...`): hai bản chỉ khác build metadata bị coi là trùng.
- Phần prerelease **không** được là số có số 0 ở đầu (`01` → sai; dùng `1` hoặc `b01`).
- **Không** dùng khoảng trắng trong version.

Bản vá nội bộ (không phát hành) do `npm run build:patch` sinh: `0.0.1-bytw.YYMMDD.bNN` — ví dụ `0.0.1-bytw.261124.b01`. Tiền tố `b` giữ số 0 ở đầu mà vẫn là SemVer hợp lệ; đặt `BUILD_NUM=7` để đánh số bản trong ngày. Lệnh này ghi đồng bộ cả 6 chỗ nên repo vẫn xanh CI sau khi build bản vá.

## Cập nhật tự động (M14)

Menu ⋮ → "Cập nhật Bytwina" hỏi `latest.json` của release mới nhất, rồi tải và cài tệp NSIS sau khi xác minh chữ ký minisign. Khoá công khai nằm trong `tauri.conf.json` → `plugins.updater.pubkey`; chỉ CI chèn, từ secret.

Một lần cho mỗi khoá (mất khoá = không bao giờ phát được bản mới cho máy đã cài):

1. Trên máy có toolchain: `cd apps/desktop && npx tauri signer generate -w ~/.tauri/bytwina.key` (đặt mật khẩu), lưu tệp khoá riêng tư an toàn, **không commit**.
2. GitHub → Settings → Secrets and variables → Actions, thêm:
   - `TAURI_UPDATER_PUBKEY` = nội dung `~/.tauri/bytwina.key.pub`
   - `TAURI_SIGNING_PRIVATE_KEY` = nội dung `~/.tauri/bytwina.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = mật khẩu đã đặt
3. Từ tag sau đó, release có thêm `latest.json`; bản đã cài tự thấy bản mới.

Thiếu secret: release vẫn tạo nhưng **không ký**, app bỏ qua bước cập nhật (không báo "đã mới nhất" sai). Bản đã ký chỉ nhận bản mới cũng có chữ ký đúng khoá.

## Giới hạn đã biết
- Bộ cài **chưa được ký số** (code signing): Windows SmartScreen sẽ cảnh báo. Chữ ký minisign ở trên chỉ chứng minh bản cập nhật đến từ bạn, không thay chứng chỉ code signing.
- Tự cập nhật cần 2 secret ở trên; nếu chưa cấu hình thì menu báo không kiểm tra được bản mới.
- Bộ cài **không đóng gói WebView2 Runtime**. Ứng dụng kiểm tra runtime khi khởi động và ghi nhật ký nếu thiếu (xem `bytwina.log` trong thư mục dữ liệu ứng dụng).
- Nhật ký `bytwina.log` không ghi URL; xoay vòng ở 512 KB.
