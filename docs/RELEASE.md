# Phát hành

## Tự động: đẩy mã lên `main` là có bản mới

Không cần tạo tag tay. Mỗi lần đẩy lên `main`:

1. `ci.yml` chạy (version, giao diện, Rust).
2. CI xanh thì `release.yml` tự chạy: build bộ cài NSIS, tạo release, công bố.
3. CI đỏ thì không có bản phát hành nào — sửa rồi đẩy lại.

Tag luôn có thêm mốc thời gian **DDMMYYHHmm theo giờ Việt Nam**, nên hai bản cùng
version vẫn không đè lên nhau: ngày 29/11/2026 09:33 → `v0.0.1-2911260933`.

| Loại | Khi nào | Tiêu đề | Trạng thái |
|---|---|---|---|
| **Bản lớn** | version trong mã nguồn cao hơn bản đã phát hành gần nhất | `v0.0.1 · 2911260933` | công khai, là bản "latest" |
| **Bản nhỏ** | version y hệt bản gần nhất — chỉ là commit mới trên `main` | `v0.0.1 · 2911260933` | công khai, đánh dấu **prerelease** |

Tiêu đề chỉ có version và mốc thời gian, không ghi "Bản lớn"/"Bản nhỏ"; loại bản
nằm ở nhãn prerelease và ở dòng ghi chú trong phần mô tả.

Bản nhỏ không lấy mất vị trí "latest" (GitHub chỉ chọn bản công khai mới nhất
**không** phải prerelease), nên người dùng đang tải bản ổn định vẫn thấy bản lớn.

Bản nhỏ chỉ được tạo khi có thay đổi trong `apps/` kể từ bản phát hành gần nhất;
đẩy tài liệu hay workflow thì workflow dừng sớm và không sinh bản trùng.

Trình tự trong một lần phát hành:

commit đã có CI xanh → `version:check` → build NSIS → `SHA256SUMS.txt`
(+ `latest.json` nếu đã cấu hình khoá ký) → tạo release **nháp** → kiểm tra đủ tệp
→ công bố. Nháp lỗi thì chỉ cần xoá, người dùng không thấy gì.

Mỗi lần chạy có Summary ngay trên trang run: tag, commit, tên tệp, kích thước,
SHA256 và có ký cập nhật hay không.

## Tăng version

**Cách 1 — trên máy (khuyến nghị):**

```bash
cd apps/desktop
npm run version:bump -- patch     # hoặc: npm run version:set -- 0.0.2
git commit -am "chore(release): v0.0.2"
git push
```

**Cách 2 — chạy tay trên GitHub:** Actions → **Release** → *Run workflow*:

- `version`: nhập `vX.Y.Z` (hoặc `X.Y.Z`) để đặt đúng số đó; hoặc
- `bump`: `patch` / `minor` / `major` để tăng một bậc;
- `draft`: bật để giữ bản nháp.

Workflow tự ghi 6 chỗ version, commit `chore(release): vX.Y.Z`, đẩy lên `main` rồi
build đúng commit đó. Lần chạy tay vẫn phải có CI xanh trên commit được phát hành,
trừ commit tăng version do chính workflow đẩy lên (GitHub không chạy workflow cho
commit do `GITHUB_TOKEN` tạo).

Version là `X.Y.Z` thuần. Bản vá nội bộ (`0.0.1-bytw.…`) sẽ bị từ chối phát hành —
build thử bằng workflow **Build Windows** thay vì phát hành.

## Sau khi phát hành

1. Mở trang release, tải bộ cài, đối chiếu `SHA256SUMS.txt` (`Get-FileHash`).
2. Cài thử trên Windows: bản cài **chưa ký số** nên SmartScreen sẽ cảnh báo.
3. Sai thì xoá bản phát hành (`gh release delete <tag>`) và đẩy bản sửa.

`package-lock.json` và `Cargo.lock` đã được commit. CI và Release dùng `npm ci` để chỉ
cài đúng phiên bản đã khóa trong `package-lock.json`; muốn đổi dependency phải cập nhật
lockfile và commit nó cùng thay đổi. Bộ cài dùng `icons/icon.ico` (khai báo trong
`bundle.icon`).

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
npm run version:check             # exit 1 nếu lệch (CI và Release đều chạy lệnh này)
npm run version:set -- 0.0.2      # ghi đồng bộ cả 6 chỗ
npm run version:bump -- patch     # tăng version rồi ghi đồng bộ
```

Quy tắc bắt buộc của script (vì Cargo/Tauri dùng `semver::Version`):

- Định dạng SemVer 2.0.0: `X.Y.Z` hoặc `X.Y.Z-<prerelease>`.
- **Không** dùng build metadata (`+...`): hai bản chỉ khác build metadata bị coi là trùng.
- Phần prerelease **không** được là số có số 0 ở đầu (`01` → sai; dùng `1` hoặc `b01`).
- **Không** dùng khoảng trắng trong version.

Bản vá nội bộ (không phát hành) do `npm run build:patch` sinh: `0.0.1-bytw.YYMMDD.bNN` —
ví dụ `0.0.1-bytw.261124.b01`. Tiền tố `b` giữ số 0 ở đầu mà vẫn là SemVer hợp lệ; đặt
`BUILD_NUM=7` để đánh số bản trong ngày. Lệnh này ghi đồng bộ cả 6 chỗ nên repo vẫn
xanh CI sau khi build bản vá.

## Cập nhật tự động

Menu ⋮ → "Cập nhật Bytwina" hỏi `latest.json` của release mới nhất, rồi tải và cài tệp
NSIS sau khi xác minh chữ ký minisign. Khoá công khai nằm trong `tauri.conf.json` →
`plugins.updater.pubkey`; chỉ CI chèn, từ secret.

Một lần cho mỗi khoá (mất khoá = không bao giờ phát được bản mới cho máy đã cài):

1. Trên máy có toolchain: `cd apps/desktop && npx tauri signer generate -w ~/.tauri/bytwina.key`
   (đặt mật khẩu), lưu tệp khoá riêng tư an toàn, **không commit**.
2. GitHub → Settings → Secrets and variables → Actions, thêm:
   - `TAURI_UPDATER_PUBKEY` = nội dung `~/.tauri/bytwina.key.pub`
   - `TAURI_SIGNING_PRIVATE_KEY` = nội dung `~/.tauri/bytwina.key`
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` = mật khẩu đã đặt
3. Bản phát hành sau đó có thêm `latest.json`; máy đã cài tự thấy bản mới.

Thiếu secret: release vẫn tạo nhưng **không ký**, app bỏ qua bước cập nhật (không báo
"đã mới nhất" sai). Bản đã ký chỉ nhận bản mới cũng có chữ ký đúng khoá.

## Các workflow khác

| Workflow | Chạy khi | Việc |
|---|---|---|
| `ci.yml` | mọi push / pull request / bấm tay | version, typecheck + build giao diện, check + clippy + test Rust |
| `release.yml` | CI xanh trên `main`, hoặc bấm tay | build + tạo release (bản lớn/nhỏ) |
| `build-windows.yml` | bấm tay | chỉ build bộ cài, tải về qua artifact, **không** tạo release |
| `screenshots.yml` | giao diện đổi trên `main`, hoặc bấm tay | chụp ảnh thật vào `docs/screenshots/` (commit có `[skip ci]`) |
| `benchmarks.yml` | thứ Hai 03:30 UTC, hoặc bấm tay | micro-probe hiệu năng (allocator mặc định vs mimalloc) |
| `security.yml` | thứ Hai 03:00 UTC, khi lockfile đổi, hoặc bấm tay | `cargo audit` + `npm audit` |

Dependabot (`.github/dependabot.yml`) mở PR cập nhật action hàng tuần, npm/crate hàng
tháng; PR phải qua CI và merge vào `main` mới sinh bản phát hành.

## Giới hạn đã biết

- Bộ cài **chưa được ký số** (code signing): Windows SmartScreen sẽ cảnh báo. Chữ ký
  minisign ở trên chỉ chứng minh bản cập nhật đến từ bạn, không thay chứng chỉ code signing.
- **Bản nhỏ không phải bản cập nhật**: nó dùng chung số version với bản lớn nên
  `latest.json` trùng version; máy đã cài sẽ không "thấy" bản nhỏ. Muốn người dùng nhận
  bản mới thì tăng version (bản lớn). Bản nhỏ để tải lại/đối chiếu build.
- Mỗi lần đẩy lên `main` đều sinh một bản phát hành; đẩy nhiều lần liên tiếp sẽ có nhiều
  bản nhỏ (workflow xếp hàng, không chạy song song). Xoá bản thừa bằng
  `gh release delete <tag>`.
- Tự cập nhật cần 2 secret ở trên; nếu chưa cấu hình thì menu báo không kiểm tra được bản mới.
- Bộ cài **không đóng gói WebView2 Runtime**. Ứng dụng kiểm tra runtime khi khởi động và
  ghi nhật ký nếu thiếu (xem `bytwina.log` trong thư mục dữ liệu ứng dụng).
- Nhật ký `bytwina.log` không ghi URL; xoay vòng ở 512 KB.
