# Nhật ký thay đổi

Mỗi phiên bản liệt kê thay đổi **so với bản trước**. Nhóm: Thêm · Thay đổi · Gỡ bỏ · Sửa · Bảo mật.

## Chưa phát hành

### Thêm
- **Tiếp tục tải xuống sau khi mất mạng**: khi WebView2 báo lượt tải bị gián đoạn và còn
  tiếp tục được, mục tải nằm trong danh sách với nhãn "Gián đoạn — có thể tiếp tục" và nút
  **Tiếp tục**; bấm là gọi `Resume` của WebView2, xong thì ghi CSDL như bình thường (không có
  dòng "thất bại" thừa). Chưa chạy thử trên máy thật.
- **Scriptlet chạy từ đầu tài liệu**: `##+js(...)` giờ được gắn qua `NavigationStarting` +
  `AddScriptToExecuteOnDocumentCreated` theo URL sắp tải, nên `set-constant`,
  `abort-on-property-read`… kịp cài trước script của trang; lần chèn sau `NavigationCompleted`
  vẫn giữ làm dự phòng. Chưa chạy thử trên máy thật.
- **Tự sao lưu CSDL mỗi ngày**: mỗi lần khởi động, nếu bản tự động mới nhất đã cũ hơn
  một ngày thì tạo một bản mới (`bytwina-auto-<mốc>.db`) ở luồng nền (VACUUM không chắn UI)
  và giữ tối đa 5 bản tự động gần nhất — bản bạn tạo tay không bao giờ bị xoá thay.
  Công tắc "Tự sao lưu mỗi ngày" trong Cài đặt → Sao lưu (mặc định bật, setting `backupAuto`).
  CHƯA compile, CHƯA chạy test — CI là nơi kiểm tra đầu tiên.
- **Bảng Tiện ích (Ctrl+Shift+U)**: năm công cụ chạy ngay trong webview, không gửi nội
  dung lên mạng — Base64 (UTF-8), mã hoá/giải mã URL, làm đẹp/thu gọn JSON, tạo mật khẩu
  ngẫu nhiên có ước lượng độ mạnh, băm SHA-256 và tạo UUID v4. Có nút sao chép, báo lỗi
  ngay trong ô kết quả; mở từ menu ⋮, bảng lệnh Ctrl+K, và ảnh `docs/screenshots/tools.png`.
- **Đọc to trong Chế độ đọc**: nút chạy/dừng cùng ô tốc độ 0.8×–2×, dùng giọng có sẵn của
  Windows qua Web Speech API (bài chia đoạn ~240 ký tự để giọng không cắt cụt). Rời chế độ
  đọc thì giọng dừng theo. Chế độ đọc chuyển sang **F9**: tổ hợp cũ Ctrl+Shift+R đã bị nhánh
  "tải lại bỏ bộ nhớ đệm" bắt trước nên trước đây chưa bao giờ mở được chế độ đọc.
- **Chip thu phóng trong omnibox**: khi mức phóng khác 100%, omnibox hiện chip `110%`;
  bấm một lần là về 100% (Ctrl+0 vẫn như cũ).
- **Phát hành tự động sau mỗi lần đẩy lên `main`**: CI xanh là `release.yml` tự build và
  phát hành, không cần tạo tag tay. Tag mang thêm mốc thời gian giờ Việt Nam —
  `v0.0.1-2911260933` (29/11/2026 09:33) — nên nhiều bản cùng version không đè nhau:
  version cao hơn bản đã phát hành là **bản lớn** (`v0.0.1 · 2911260933`, công
  khai, là bản "latest"), cùng version là **bản nhỏ** (`v0.0.1 · 2911260933`,
  đánh dấu prerelease để không lấy mất vị trí latest). Tiêu đề chỉ ghi version và mốc
  thời gian, không ghi "Bản lớn"/"Bản nhỏ"; bản nhỏ chỉ sinh khi `apps/` có thay đổi
  so với bản gần nhất. Release tạo ở dạng nháp, kiểm tra
  đủ tệp rồi mới công bố. Chạy tay có thể chọn `bump` (patch/minor/major) hoặc nhập số
  cụ thể: workflow tự ghi 6 chỗ version, commit `chore(release): vX.Y.Z` rồi build đúng
  commit đó. Đã chạy thật trên GitHub Actions: bản lớn đầu tiên `v0.0.1-3011260644`
  (30/11/2026 06:44) ra đời từ một lần đẩy lên `main`, đủ bộ cài NSIS + `SHA256SUMS.txt`
  (chưa có `latest.json` vì chưa đặt secret ký cập nhật). Nhánh **bản nhỏ** cũng đã chạy
  thật: `v0.0.1-3011261123` (30/11/2026 11:23) ra dạng prerelease và không lấy mất vị trí
  "latest" của bản lớn.
- **Tắt/bật từng danh sách chặn quảng cáo**: Cài đặt → Chặn quảng cáo liệt kê từng
  danh sách với ô chọn; tắt một danh sách thì engine dựng lại không có nó (file vẫn
  nằm trên đĩa và vẫn hiện trong danh sách để bật lại). Luật riêng custom.txt không
  nằm trong diện tắt. Lựa chọn lưu ở setting adblockListsOff và được nạp trước khi
  engine khởi động. CHƯA kiểm chứng runtime.
- **Mở thư mục danh sách, xem mốc cập nhật**: nút "Mở thư mục danh sách" (đường dẫn
  do Rust giữ) để thả thêm file .txt của người dùng, và Cài đặt hiện "Cập nhật lần
  cuối" bên cạnh số request đã chặn.
- **Đổi danh sách/luật có hiệu lực ngay trên tab đang mở**: sau khi cập nhật danh
  sách, tắt/bật một danh sách, lưu luật riêng hay đổi công tắc chặn, Rust áp lại bộ
  lọc thẩm mỹ cho mọi tab đang mở (cosmetic::refresh_all) thay vì đợi lượt tải sau.
  CHƯA kiểm chứng runtime.
- **Scriptlet `##+js(...)` cho bộ chặn quảng cáo**: engine nay mang sẵn 8 scriptlet viết tay
  theo đúng tên và thứ tự tham số của uBlock Origin — `set-constant`, `abort-on-property-read`,
  `no-web-rtc`, `window.open-defuser`, `prevent-fetch`, `json-prune`, `no-setTimeout-if`,
  `no-setInterval-if` (kèm tên viết tắt `set`, `aopr`, `nowebrtc`, `popup`, `no-fetch-if`) — nên
  luật `##+js(...)` của EasyList/ABPVN chạy thật thay vì bị bỏ qua; tên lạ vẫn bỏ qua im lặng.
  Script chạy sau khi trang tải xong (cùng lượt với CSS) nên chỉ chặn được hành vi xảy ra sau
  đó, và mỗi bộ chỉ chạy một lần trên một trang. CHƯA kiểm chứng runtime.
- **Mở lại tab vừa đóng (Ctrl+Shift+T)**: danh sách nhớ 10 tab gần nhất nằm ở Rust
  nên giữ nguyên tiêu đề và không mất khi toolbar nạp lại; chế độ riêng tư và tab
  trống không được nhớ. Menu ⋮ có thêm mục "Mở lại tab vừa đóng". CHƯA kiểm chứng
  runtime.
- **Chuyển động khi tab xuất hiện, khi đóng bảng và khi hiện nhắc quyền**: tab mới
  hiện dần, bảng ⋮/danh sách đóng bằng animation thu về góc (trước đây tắt ngay
  trong khi lúc mở lại trượt vào), chip nhắc quyền trượt vào. Tất cả tắt theo cả
  `prefers-reduced-motion` của Windows và công tắc Giảm chuyển động trong Cài đặt.
- **Trang lỗi điều hướng**: khi tài liệu chính của tab tải hỏng (sai tên miền, mất mạng, chứng
  chỉ lỗi), tab hiện trang lỗi thay vì giữ nguyên trang cũ: URL, lý do ngắn, nút "Thử lại".
  Ghi đè DOM nên không sinh thêm mục lịch sử như `NavigateToString`. CHƯA kiểm chứng runtime.
- **Tiến độ và nút huỷ cho tải xuống**: panel ⤓ có thanh tiến độ + số byte của từng
  lượt đang chạy, nút Huỷ, và nút "Mở tệp"/"Thư mục" cho mục đã xong. Đọc thẳng
  `ICoreWebView2DownloadOperation` vì sự kiện tải của Tauri không có số byte. CHƯA
  kiểm chứng runtime.
- **Gỡ origin HTTP đã cho phép**: Cài đặt → HTTP liệt kê các origin đã nhớ và cho gỡ
  từng cái; bấm Gỡ thì lần sau vào origin đó lại bị hỏi. CHƯA kiểm chứng runtime.
- **Mở thư mục sao lưu**: nút cạnh "Tạo bản lưu" để mở đúng thư mục chứa các tệp
  `bytwina-*.db`.
- **Hộp thoại cho phép HTTP theo origin**: `http://` ngoài localhost vẫn bị chặn mặc định,
  nhưng lần đầu vào một origin thì hỏi (router, NAS, máy in, trang nội bộ), có thể nhớ lựa chọn
  vào `settings.httpAllowedOrigins`; trả lời xong là mở lại đúng URL đang chờ. CHƯA kiểm chứng
  runtime.

### Sửa
- **Thẻ tải xuống dùng biểu tượng SVG** thay emoji 📄📁 ✓✕ (nét 1.7 như thanh công cụ);
  tải lỗi nay đổi màu đỏ thật — quy tắc cũ dựa vào `::contains()`, thứ CSS không có.
- **Chế độ đọc**: ba nút nền/chữ và nút đóng thay emoji ☕☀🌙✕ bằng icon SVG.
- **Chế độ đọc: ba nút nền kem/sáng/tối chưa bao giờ có tác dụng** — chủ đề được gắn
  vào `.rv-body` bằng effect khi khung còn ở trạng thái "đang trích xuất" (chưa có phần
  tử), nên attribute không bao giờ được đặt; nay truyền thẳng qua `data-theme`.
- **Menu ⋮ bị đẩy phím tắt ra ngoài bảng**: `.menu-list` là grid với track `auto` nên
  hàng dài lấy min-content và rộng hơn bảng; nay dùng `minmax(0, 1fr)`, bảng 360px và
  nhãn "Chế độ riêng tư" gọn lại (tooltip thanh công cụ giữ nguyên câu dài).
- **Bảng Tiện ích bị cắt ở đáy**: bảng nằm trong webview thanh công cụ cao 96px và
  không được tính vào điều kiện `panel_open`, nên chỉ thấy một dải cao 96px; nay đã thêm
  vào lớp phủ để webview nới phủ cửa sổ như các bảng khác.
- **Tab dọc**: thanh dấu trang nằm sau navbar trong cột 260px nên luôn bị cắt ở đáy cửa
  sổ; nay ẩn hẳn ở bố cục dọc thay vì để dải trống. Thẻ tải xuống cũng neo hai bên trong
  cột thay vì góc phải 16px (trước bị cắt mất nửa thẻ).
- **Tương phản chữ phụ**: `--faint` #6b7480 chỉ đạt 4,29:1 trên nền xám, nay #646d78
  (4,76:1); màu xanh thương hiệu đậm lại #059669 để ổ khoá/HTTPS và dấu ✓ đạt ≥3:1, và
  `.hint.ok` dùng #15803d.
- **Menu ⋮ 13px → 14px**, phím tắt trong menu 11px → 12px, meta thẻ tải xuống 11px → 12px
  cho khớp thang chữ 12/14/20/28 mà `design.css` đã chốt.
- **Nút đóng/ghim trên tab không hiện khi Tab tới bằng bàn phím**: thêm `:focus-visible`
  cho `.tab-btn` và vòng focus của tab lùi vào trong để không bị `overflow` cắt.

### Thay đổi
- **Trang tab mới và thanh dấu trang theo Chrome/Edge**: logo tab mới dùng đúng logo
  ứng dụng (38px, lấy từ `icon.ico` 256px) thay cho ảnh 30px mờ; thẻ phím tắt phẳng
  (bỏ viền/nền, chỉ đổi nền khi rê); mỗi mục dấu trang chỉ còn một icon (trước hiện cả
  favicon lẫn chữ cái), cao 28px, nhãn 12.5px cắt bằng ellipsis; thanh tìm (Ctrl+F)
  dời xuống góc dưới-phải để không đè lên dải tab; thêm kiểu cho trích dẫn ở layout
  "Con trỏ" (trước dùng blockquote mặc định của trình duyệt).

### Sửa
- **Bấm khiên chặn quảng cáo là cả cửa sổ trắng**: bảng khiên nằm trong danh sách
  lớp phủ nên mở nó là ẩn webview trang, mà webview thanh công cụ lại đục hoàn toàn
  (đặt `height: 100vh`), nên dưới navbar chỉ còn nền trắng. Nay thông tin khiên mở
  thành một **hàng ngang đầy bề rộng** ngay dưới navbar (dưới thanh dấu trang nếu
  thanh đó đang hiện): chiều cao hàng được đo từ DOM rồi báo cho Rust qua
  `toolbar_extra`, trang dịch xuống thay vì biến mất. Hàng chỉ cao 64px nên không
  chiếm chỗ như hộp nổi cũ, và nó tự nới thêm khi có lời hỏi quyền.
- **Tab ghim chỉ còn một vệt màu**: tab ghim 44px vẫn giữ nút ghim/đóng trong bố cục
  (chỉ ẩn nhãn) nên nội dung rộng hơn tab, favicon bị đẩy ra ngoài và `overflow:
  hidden` cắt lại thành một vệt 4px bên phải. Nay tab ghim bỏ hẳn hai nút, đệm 0 và
  canh giữa favicon.
- **Quầng xanh đậm quanh ô địa chỉ và ô tìm của tab mới**: `Polish.css` (nạp sau
  `styles.css` vì App import nó) đặt lại `box-shadow: 0 0 0 3px var(--ring)` với
  alpha 0.65, đè mất kiểu quầng nhẹ; đã bỏ các khai báo trùng đó.
- **Thẻ tải xuống đè lên bảng đang mở**: lớp phủ bảng có `z-index: 40` trong khi thẻ
  tải xuống là 100; nay lớp phủ 110 (vẫn dưới hộp hỏi HTTP 130).
- **Giao diện chữ nhỏ, icon lệch cỡ**: thang chữ gom về Body 14/20 (trước 13px rời
  rạc), Segoe UI Variable đứng đầu font stack (Inter không được bundle nên trước đây
  mỗi máy một khác), bỏ các weight 550/650/750 (Segoe giả đậm), nhãn tab 12.5px,
  huy hiệu khiên 9.5px thay cho 8px.
- **Icon nét mảnh bị mờ và không đồng đều**: bộ SVG về một độ dày 1.7px, ba chấm ⋮
  cùng độ đậm với bộ nét, icon thanh công cụ 19px, chip omnibox 28×28/17px.
- **Nút thanh công cụ trông như hộp**: bỏ viền + nền mặc định, chỉ hiện nền khi rê
  hoặc đang bật (Chrome/Edge), thêm trạng thái :active.
- **Mục đang chọn trong Cài đặt gần như vô hình** (chữ trắng trên nền accent nhạt,
  1.17:1): nay nền nhấn nhạt + chữ nhấn + dải 3px trái, khai báo một chỗ thay vì ba
  tệp CSS đè nhau.
- **Viền hover phát sáng xanh khắp nơi**: `--border-strong` đang bằng màu nhấn,
  nay là xám trung tính; vòng focus dùng màu nhấn đặc (≥3:1) thay cho alpha 0.3.
- **Chữ phụ quá nhạt** (`--faint` 3.1:1 trên trắng): nâng lên 4.6:1 ở cả hai chủ đề.
- **Huy hiệu "0" luôn hiện trên khiên**: chỉ hiện khi thật sự có mục bị chặn, giống
  Chrome.
- **Lớp phủ cắt ngang thanh địa chỉ** (bảng nổi, Cài đặt, trang tab mới): cả ba đặt
  cứng `top: 60px` trong khi thanh công cụ cao 96px, nên 36px dưới của navbar bị
  phủ mờ và hiện ra như một hàng nút "bóng ma". Nay dùng biến `--toolbar-h`, tự
  cộng 34px khi có thanh dấu trang.
- **Thanh dấu trang không bao giờ hiện**: nó nằm trong navbar cao 52px nên bị co về
  0px, và vùng nội dung luôn bắt đầu ở 96px nên có hiện cũng bị webview trang che.
  Nay là hàng riêng dưới navbar; toolbar báo độ cao cộng thêm cho Rust qua lệnh mới
  `toolbar_extra` để vùng nội dung dịch xuống đúng.
- **Ctrl+F rồi gõ ngay thì chữ rơi vào trang**: ô tìm không nhận focus, nay tự focus
  và bôi đen sẵn. Nút ✕ của thanh tìm chỉ xóa tô sáng chứ không đóng thanh; nay đóng.
- **Ctrl+\ không làm gì**: lệnh gửi chính tab đang hoạt động làm ô phải nên backend
  luôn từ chối. Nay chọn tab kế bên để chia, và tắt chia khi đang chia.
- **Ctrl+K gõ "dau trang" rồi Enter lại lưu trang**: kết quả chỉ lọc theo thứ tự khai
  báo, không tính điểm; nay khớp ở đầu từ và vị trí khớp sớm được xếp trước, nên
  "Mở dấu trang" đứng trên "Lưu trang này vào dấu trang".
- **Lịch sử đầy mục rỗng**: mỗi tab mới (`about:blank`) và trang `bytwina://` đều
  được ghi; nay chỉ ghi http/https.
- **Menu chuột phải trên tab là menu của trang** (Lùi/Làm mới/Lưu thành/In/Kiểm tra):
  nay có menu riêng của tab — chuyển tới, tải lại, nhân bản, ghim/bỏ ghim, đóng,
  đóng các tab khác.
- **Tệp log phình rất nhanh**: mức log mặc định là TRACE; nay bản phát hành ghi từ
  Warn trở lên, bản debug ghi từ Debug.
- **Ghi chú bản nhỏ lặp lại ghi chú bản lớn**: bản nhỏ giữ nguyên version nên bước
  chọn mục CHANGELOG lấy đúng mục `## 0.0.1` và lặp lại ghi chú của bản lớn, trong khi
  thay đổi mới nằm ở `## Chưa phát hành`. Nay bản nhỏ lấy phần "Chưa phát hành", bản
  lớn vẫn lấy mục của version.
- **Mô tả bản phát hành ghi dung lượng `0 MB`**: bước checksum lấy `.Length` trên chuỗi
  đường dẫn thay vì trên tệp, nên mọi bản đều báo 0 MB. Nay đọc kích thước thật của tệp.
- **Release đỏ ở bước "Chốt version" dù logic đúng**: GitHub bọc mỗi bước `shell: pwsh`
  bằng `exit $LASTEXITCODE`, nên lệnh `gh api .../git/ref/tags/<tag>` trả 1 vì tag chưa
  tồn tại (đúng như mong đợi) lại làm cả bước bị đánh dấu hỏng, kéo theo bước Tóm tắt
  đỏ vì thiếu `SHA256SUMS.txt`. Nay hai bước tự đặt `exit 0` ở cuối và phần tóm tắt đọc
  tệp thiếu một cách an toàn. Đã sửa và chạy lại thành công trên Actions.
- **Bộ lọc thẩm mỹ vẫn ẩn phần tử khi đã tắt chặn**: luồng hỏi class/id rồi chèn CSS
  không kiểm tra công tắc chặn hay danh sách trang đã tắt, nên "tắt chặn quảng cáo"
  chỉ ngừng chặn request còn phần tử đã ẩn vẫn bị ẩn. Nay tắt chặn (toàn cục hoặc
  theo trang) thì chèn script trả trang về như cũ, và trang được áp lại ngay khi đổi
  công tắc.
- **Bấm "Cập nhật danh sách" không ghi mốc thời gian**: mốc adblockLastUpdate chỉ
  được ghi ở nhánh tự cập nhật lúc khởi động, nên sau khi bấm cập nhật tay, lần chạy
  sau vẫn thấy mốc cũ và tải lại toàn bộ danh sách ngay. Nay lệnh adblock_update ghi
  mốc và trả về updated.
- **Mở tệp đã tải không mở được**: nút "Mở tệp"/"Thư mục" (bảng ⤓ và thông báo góc
  màn hình) đi qua `file_open_external`, mà lệnh đó chỉ mở tệp người dùng tự chọn
  trong hộp thoại, nên luôn báo "tệp này chưa được chọn trong phiên hiện tại". Nay
  có `downloads_open` lấy đường dẫn từ CSDL theo id, cũng như `backup_open_folder`
  tự dựng đường dẫn thư mục bản lưu ở phía Rust.
- **Mục "Trang mới" trong Cài đặt**: khối cài đặt bố cục trang mới đã có sẵn trong ô
  nội dung nhưng thiếu trong mục lục nên không bấm tới được; nay có mục riêng. Chuỗi
  của ô luật chặn tùy chỉnh cũng chuyển sang `t()` thay vì viết cứng.
- **Phím tắt vẫn chạy khi focus nằm trong trang** (Windows): bắt thêm
  `AcceleratorKeyPressed` ở tầng WebView2 nên `Ctrl+T`/`W`/`L`/`R`, `Ctrl+1..9`,
  `Ctrl+Tab`, `F1`/`F5`/`F6`/`F11`, `Alt+←/→/Home` hoạt động cả khi đang gõ trong ô
  nhập liệu của trang hoặc khi trang chặn script của ứng dụng. Tập phím giống hệt
  đường chuyển phím cũ nên không có tổ hợp mới nào bị chiếm. CHƯA kiểm chứng runtime.

### Thay đổi
- **Viết lại toàn bộ workflow GitHub Actions**: action hiện hành (checkout v7,
  setup-node v7, upload-artifact v7), cache npm, `timeout-minutes` cho mọi job,
  `concurrency` để lần đẩy sau không giẫm lần trước, và job Release không còn phải
  chờ CI bằng vòng lặp 15 phút — nó được CI gọi thẳng (`workflow_run`) khi CI xanh
  trên `main`. `build-windows.yml` bỏ bước cài Node bằng chocolatey, dùng chung
  toolchain/cache với release; `screenshots.yml` commit ảnh kèm `[skip ci]` để không
  kéo theo release; thêm `.github/dependabot.yml` (action hàng tuần, npm/crate hàng
  tháng). Đã chạy thật: `CI` xanh trên `81bed88`, `Release` theo sau và phát hành thành công;
  nhật ký chỉ đọc được qua API công khai nên lỗi được đọc bằng annotation.
- **CHANGELOG**: gộp hai mục `0.0.5` trùng tiêu đề và ghi rõ mốc đánh lại số phiên bản.
- **Version do một script quản lý**: `apps/desktop/scripts/version.mjs` là nguồn duy nhất
  (`show`/`check`/`set`/`bump`/`patch-build`). CI có job `version` gọi `version:check` nên
  6 chỗ khai báo version lệch nhau là đỏ; `release.yml` dùng `version.mjs set` thay cho khối
  PowerShell tự sửa 5 tệp. `tauri.conf.json` và `package-lock.json` được kéo về `0.0.1`
  (trước đó là `0.0.5`, tức bộ cài mang số khác số hiển thị trong app).

## 0.0.1 — 2026-11-23

> Số phiên bản được đánh lại từ `0.0.1` cho bản công khai đầu tiên. Các mục
> `0.0.2`–`0.0.5` bên dưới là lịch sử phát triển **trước** lần đánh lại số, giữ
> nguyên để tra cứu; đừng đọc chúng như phiên bản mới hơn `0.0.1`. Manifest
> (`Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `package.json`,
> `package-lock.json`) đều đang là `0.0.1`.

### Phiên bản đầu tiên phát hành (tóm tắt)

#### Duyệt web
- Đa tab WebView2 thật, tab dọc/ngang, ghim tab, nhóm tab, chia màn hình (split view).
- Thanh địa chỉ nhận tên miền, `localhost:3000`, `host:port`; từ khóa đi qua công cụ tìm kiếm (DuckDuckGo/Google).
- Trang nội bộ `bytwina://settings`, `bytwina://history`, `bytwina://downloads`…

#### Riêng tư và bảo mật
- Chế độ riêng tư InPrivate thật của WebView2; không ghi lịch sử, không ghi phiên.
- Chặn quảng cáo/tracker ở tầng request (EasyList, EasyPrivacy, uBlock, ABPvn); nút khiên tắt theo từng trang.
- Quyền trang web (camera, micro, vị trí, thông báo…) hỏi từng lần, lưu theo origin.
- Kho mật khẩu mã hóa AES-256-GCM, khóa suy ra bằng Argon2id.
- Chặn trang `http://` không mã hóa (trừ localhost).

#### Xem tệp cục bộ (Ctrl+O)
- Hộp thoại native chọn tệp; Rust đọc và trả nội dung qua IPC, không nạp `file://` vào tab.
- Ảnh (PNG/JPG/GIF/WebP/BMP/ICO/AVIF), văn bản/code (hơn 90 đuôi), Markdown (Xem trước/Nguồn), PDF (pdf.js: phân trang, zoom, xoay, nền tối, chọn/copy chữ).
- JSON tự định dạng, XML nút Định dạng/Nguồn, ảnh zoom bằng con lăn.
- Giới hạn: ảnh 20 MB, văn bản 2 MB, PDF 25 MB; Word/Excel/PowerPoint chưa đọc được, mời mở ngoài.

#### Công cụ mới
- **Ctrl+F**: Tìm trong trang (tô màu, cuộn đến kết quả).
- **Ctrl+P**: In trang. **Ctrl+S**: Lưu trang dưới dạng HTML.
- **Ctrl+Shift+Q**: Mã QR trang hiện tại (chép/tải/mở tab mới).
- **Ctrl+Shift+C**: Color Picker (lấy màu từ trang).
- **Ctrl+Shift+R**: Chế độ đọc (Reader View, nền kem/sáng/tốt, chỉnh font).
- **Ctrl+Shift+B**: Hiện/ẩn thanh dấu trang.
- **F3 / Shift+F3**: Tìm tiếp theo/trước đó trong trang.
- **Ctrl+Shift+D**: Đánh dấu tất cả tab đang mở.
- **F12 / Ctrl+Shift+I**: DevTools. **Ctrl+Shift+J**: Console. **Ctrl+U**: Xem mã nguồn.

#### Giao diện
- Sáng/tối/theo hệ thống, chọn ngôn Việt/Anh.
- Thanh dấu trang (Bookmarks Bar) ngay dưới ô địa chỉ.
- Trang tab mới: Blank / Dashboard (đồng hồ + quick links) / Focus (quote).
- Cài đặt kiểu master-detail, ô tìm kiếm trong cài đặt.

---

## 0.0.5 — 2026-11-21 (so với 0.0.4)

### Thêm (Add)
- **Hệ tiện ích v1 (lõi chạy được)**:
  - Cài tiện ích từ **thư mục** hoặc **tệp .zip/.bytwina-ext**; xem manifest và duyệt từng quyền trước khi cài.
  - Quản lý trong bảng **Tiện ích** (menu ⋮ hoặc `bytwina://extensions`): bật/tắt, cấp/thu hồi quyền, xóa dữ liệu riêng, gỡ tiện ích.
  - Manifest `manifest_version: 1` với `content_scripts` (`matches`, `exclude_matches`, `js`, `css`, `run_at` = `document_start` / `document_end` / `document_idle`), `permissions` và `host_permissions`.
  - Content script `document_start` chạy trước script của trang bằng `AddScriptToExecuteOnDocumentCreated`; `document_end`/`document_idle` do Rust chèn khi trang tải xong.
  - Bridge trong trang có kiểm quyền: `storage.local` (5 MB riêng mỗi tiện ích), `tabs.query/getCurrent/navigate`, `network.fetch` (chặn mạng nội bộ, giới hạn 5 MB/lần), `notifications`, `dom.*` cơ bản.
  - Mỗi tiện ích có token ngẫu nhiên riêng theo tab; Rust kiểm tra lại token, quyền, URL nguồn và hạn mức — không tin dữ liệu từ JavaScript.
  - Schema CSDL v8: thêm `extension_assets` và `extension_logs` bên cạnh `extensions`, `ext_permissions`, `ext_storage`.
- **Giới hạn có chủ đích:** chưa có marketplace/chữ ký; `background` là simulated background theo vòng đời tab, còn `popup/options_page` được mô phỏng bằng UI của Bytwina. Content script chạy trong main world (xem `docs/SECURITY.md`).
- **Xem tệp cục bộ (Ctrl+O)**:
  - Nút **Mở tệp** dùng hộp thoại hệ thống; Rust đọc tệp rồi trả nội dung cho khung xem riêng. Không nạp `file://` vào tab nên trang web không truy cập được đĩa.
  - Hỗ trợ ảnh (PNG, JPG, GIF, WebP, BMP, ICO, AVIF), văn bản/code (hơn 90 đuôi), Markdown (chuyển **Xem trước** / **Nguồn**) và PDF.
  - **PDF viewer bằng pdf.js**: phân trang, zoom, xoay, **vừa khung**, **nền tối**, chọn/copy chữ trong trang và tải xuống; không dùng iframe mặc định của WebView2.
  - **Highlight code bằng Shiki**: tô màu cú pháp theo chủ đề sáng/tối, số dòng, ngắt dòng; hỗ trợ hơn 80 ngôn ngữ theo đuôi tệp.
  - **JSON/XML**: tự định dạng JSON hợp lệ, nút Định dạng/Nguồn cho XML, kiểm tra lỗi và **Chép thu gọn**.
  - **Ảnh**: zoom bằng con lăn hoặc nút, kéo để di chuyển khi phóng to, nháy đúp để phóng/thu, tải xuống.
  - Ảnh tối đa 20 MB, văn bản 2 MB (phần dư bị cắt và báo rõ), PDF 25 MB. Tệp Word/Excel/PowerPoint chưa đọc được; UI mời **Mở ngoài** bằng ứng dụng khác.
  - Rust chỉ đọc tệp người dùng đã chọn qua hộp thoại trong phiên hiện tại: đường dẫn được canonicalize và đối chiếu allowlist trước mỗi lần đọc.
  - CSP thêm `worker-src 'self' blob:`, `'wasm-unsafe-eval'` cho pdf.js/Shiki và `blob:` cho ảnh/font; chưa kiểm chứng runtime Windows.

- **Ghi chú gắn trang web (URL-Attached Notes)**:
  - Mỗi URL có một ghi chú Markdown riêng, lưu trong bảng `page_notes` của SQLite. Mở lại trang, chip **Ghi chú** xuất hiện ngay trong omnibox để mở lại nội dung.
  - Markdown được parse bằng `pulldown-cmark` và khử HTML nguy hiểm bằng `ammonia` phía Rust trước khi hiển thị, nên không render Markdown thô trong webview.
  - Có chế độ **Xem trước** / **Chỉnh sửa**, xóa ghi chú và **Xuất Markdown** toàn bộ ghi chú ra tệp `.md`.
- **Phiên lưu có tên (Named Sessions)**:
  - Lưu danh sách tab hiện tại (kèm tab ghim và nhóm tab) dưới một tên tự chọn, ví dụ "Công việc" hay "Nghiên cứu".
  - Khôi phục hoặc xóa từng phiên trong menu **Phiên đã lưu** và trong **Cài đặt → Phiên đã lưu**; khôi phục mở thêm tab, không đóng tab đang mở.
  - Tự động lưu phiên định kỳ giãn từ 30 giây lên **60 giây** để giảm ghi đĩa.
- **Nhập / Xuất Bookmark (Chrome Import & HTML Export)**:
  - Tích hợp tính năng 1-click **Nhập từ Chrome**: Tự động phát hiện và đọc tệp Bookmarks trong profile Google Chrome mặc định trên Windows (`%LOCALAPPDATA%\Google\Chrome\User Data\Default\Bookmarks`), giữ nguyên cấu trúc thư mục.
  - Hỗ trợ **Xuất HTML Bookmark chuẩn**: Xuất toàn bộ dấu trang ra tệp định dạng chuẩn Netscape HTML để dễ dàng chuyển sang bất kỳ trình duyệt nào khác.
- **Killer Feature: Focus Mode (Chế độ tập trung)**:
  - Bấm phím tắt **`Ctrl+Shift+F`** để ẩn sạch toàn bộ Tab bar, thanh điều hướng và menu, trả lại 100% diện tích màn hình cho trang web mà không xung đột với F11 Fullscreen của Windows.
  - Tích hợp một thanh tiến trình đọc mỏng tinh tế (`focus-progress`) ở cạnh trên cùng cửa sổ để theo dõi trạng thái tải trang. Bấm vào thanh này sẽ thoát nhanh chế độ tập trung.
- **Dịch vụ SQLite Favicon Cache (Rust Background Service) kèm TTL 7 ngày**:
  - Bổ sung bảng CSDL `favicons` lưu trữ data URI base64 của biểu tượng trang web theo domain, có cơ chế thời hạn hết hạn 7 ngày để tự động làm mới favicon.
  - Background service tự động tải favicon độ phân giải cao và lưu cache offline, giúp tab hiển thị tức thì mà không cần phụ thuộc vào mạng mỗi lần mở lại.
- **Spring Physics Animation (Hiệu ứng động quán tính tự nhiên)**:
  - Nâng cấp chuyển động của Tab và các bảng điều khiển Panel bằng hàm vật lý lò xo `cubic-bezier(0.34, 1.56, 0.64, 1)`.
  - Hiệu ứng tab hover có độ nảy nhẹ (overshoot `translateY(-2px) scale(1.01)`). Tôn trọng thiết lập `prefers-reduced-motion` của Windows.
- **Chuẩn hóa bộ Icon hệ thống**:
  - Tinh chỉnh toàn bộ biểu tượng SVG trong `Icons.tsx` theo chuẩn Lucide nét 1.8px sắc nét, đồng bộ tỷ lệ và cân đối trên mọi độ phân giải.
- **Tối ưu Adblock chuyên sâu cho YouTube, TikTok (chuẩn CSS)**:
  - Loại bỏ các cú pháp không hợp lệ như `:contains()` để tránh parser CSS WebView2 bị silent fail.
  - Bổ sung danh sách `ublock-quick-fixes` chuyên trị các chiến dịch chặn adblock của YouTube và dùng thuộc tính ổn định `div[data-e2e='feed-ad']` cho TikTok.
- **Omnibox Thông minh (Smart Address Bar)**:
  - **Tính toán nhanh trực tiếp**: Nhập các phép toán (vd `100*5+20`, `25/5 + 10`) sẽ lập tức hiển thị kết quả ngay trong thanh gợi ý. Bấm vào để sao chép kết quả.
  - **Parser số học riêng**: Không dùng `Function`/`eval`; biểu thức do người dùng gõ không bao giờ được thực thi như JavaScript.
  - **Gợi ý tức thì (Instant Suggestions)**: Gộp dấu trang và lịch sử, lọc mờ theo từ khóa, tối đa 8 kết quả, debounce 150ms; điều hướng bằng phím ↑/↓ và Enter.
  - **Kết quả gợi ý**: Dropdown hiển thị tiêu đề + URL, mục đang chọn có nền nổi bật; dấu trang được ưu tiên trước lịch sử.
  - **Phím tắt tìm kiếm đa công cụ (Search Engine Shortcuts)**: Nhập tiền tố `!g <từ khóa>` (Google), `!d` (DuckDuckGo), `!b` (Bing), `!y` (YouTube), `!w` (Wikipedia) để tìm kiếm trực tiếp trên dịch vụ mong muốn mà không cần đổi cài đặt mặc định.
- **Hệ thống phím tắt phong phú & sửa lỗi không nhận phím**:
  - Bắt sự kiện với capture phase giúp phím tắt không bị nuốt bởi các phần tử nội dung con.
  - Bổ sung phím tắt: `Ctrl+W` (đóng tab), `Alt+D` / `F6` (chọn thanh địa chỉ), `F5` / `Ctrl+Shift+R` (tải lại trang), `Ctrl+1..8` (nhảy đến tab tương ứng), `Ctrl+9` (nhảy đến tab cuối), `Alt+Home` (về trang chủ).
- **Giao diện Modern Glassmorphism (Phong cách Chrome & Cốc Cốc)**:
  - Thanh Tab bo tròn 12px, tab đang chọn nổi bật với hiệu ứng kính mờ (frosted glass), viền sáng phản quang trên đỉnh và bóng đổ đa tầng.
  - Favicon thật của website được tải trực tiếp cho từng tab (không chỉ newtab), với chữ cái dự phòng khi offline.
  - Kích thước biểu tượng nút công cụ được nâng lên (32px / icon 18px) dễ bấm và trực quan hơn.
  - Trang Cài đặt mở toàn trang độc lập (Master-Detail layout) thay vì popup, chuyển đổi từng mục mượt mà.
  - Thanh địa chỉ Omnibox dạng Pill mềm mại hoàn toàn bo tròn (`border-radius: 9999px`), có hiệu ứng viền phát sáng (focus glow) và icon khiên bảo mật trực quan.
  - Các mục Cài đặt được tổ chức theo khối Card Group bo góc hiện đại, tự động nổi khối khi rê chuột.
- **Chặn quảng cáo động (Dynamic Adblock & MutationObserver)**:
  - Tích hợp `MutationObserver` phát hiện và dập tắt các phần tử quảng cáo sinh ra động bằng JavaScript trên các Single Page App (SPA) mà không cần tải lại trang.
- **Bộ danh sách chặn quảng cáo tối ưu cho người Việt**:
  - Tích hợp thêm bộ lọc ABPVN, uBlock Filters và uBlock Privacy vào bộ lọc mặc định.

### Thay đổi (Change)
- **Tên hiển thị tab rỗng**: Đổi từ chuỗi thô `about:blank` sang tên thân thiện `Thẻ mới`.
- **Dark Mode**: Chuyển sang tông màu tối sâu (`#0d1117`), tăng độ tương phản và viền phản quang giúp dịu mắt và sang trọng hơn.
- **Tự động khóa Kho mật khẩu**: Nâng cấp thời gian tự động khóa mặc định lên 15 phút (thay vì không bao giờ khóa) để bảo vệ tài khoản khi rời máy.
- **Tối ưu tốc độ CI/CD**: Chạy song song độc lập giữa Frontend và Rust, tự động gom toàn bộ lỗi vào bảng thông báo trong 1 lần chạy duy nhất.

### Sửa lỗi (Fix)
- **Lỗi Race Condition khi tắt trình duyệt**: Khắc phục hiện tượng app bị đóng trước khi WebView2 xóa xong cookie (`clearOnExit`) hoặc trước khi lưu xong phiên duyệt web.
- **Lỗi rò rỉ phiên trong Chế độ riêng tư (Private Mode)**:
  - Ngăn chặn hoàn toàn việc ghi lịch sử tải file khi đang bật InPrivate.
  - Chặn lưu danh sách tab ẩn danh vào bộ nhớ phiên tab tự động.
  - Reset toàn bộ cache hỏi quyền trang web khi bật/tắt chế độ riêng tư.
- **Lỗi cú pháp PowerShell trong Action Release**: Sửa lỗi tham chiếu biến `$sigFile:` gây dừng script build.

### Bảo mật (Security)
- **Content Security Policy (CSP)**: Thiết lập CSP nghiêm ngặt cho webview thanh công cụ, ngăn chặn hoàn toàn nguy cơ chèn script độc hại vào tầng điều khiển.
- **Khắc phục lỗi Path Traversal trong Backup**: Chặn ký tự ổ đĩa `:` trên Windows để đảm bảo tệp sao lưu không bị ghi lệch khỏi thư mục an toàn.
- **Origin Permission chặt chẽ**: Cố định kiểm tra tên miền theo ID phía Rust, loại bỏ lỗ hổng can thiệp từ giao diện.

## 0.0.4 — 2026-11-20 (so với 0.0.3)

### Thêm
- **Kho mật khẩu mã hóa** (M11): mật khẩu chủ suy khóa bằng Argon2id, từng mục mã hóa AES-256-GCM. Thêm, sửa, xóa, tìm; hiện và sao chép mật khẩu; tự khóa sau 1–60 phút hoặc khóa tay; xóa toàn bộ kho khi quên mật khẩu chủ. Mật khẩu chủ không được lưu; khóa chỉ nằm trong RAM. Chưa tự điền mật khẩu vào form.
- **Quyền trang web** (M12): camera, micro, vị trí, thông báo… được hỏi từng lần, có thể nhớ theo origin. Cài đặt liệt kê quyền đã lưu và cho xóa theo từng trang.
- **Sao lưu và khôi phục CSDL** (M13): tạo bản sao bằng `VACUUM INTO` trong thư mục `backups`, xem danh sách kèm kích thước và thời gian, xóa từng bản. Khôi phục được áp dụng ở lần khởi động kế tiếp, trước khi mở CSDL; CSDL cũ được giữ trong thư mục `pre-restore-<thời gian>`.
- **Lọc thẩm mỹ** (M4b): ẩn phần tử quảng cáo bằng CSS sau khi trang tải xong.
- **Tự cập nhật** (M14): kiểm tra và cài bản mới từ GitHub Releases; chỉ cài bản có chữ ký khớp khóa công khai. Mục menu ⋮ "Cập nhật Bytwina".
- **Hệ thống** trong Cài đặt: khởi động cùng Windows; mở trang "Ứng dụng mặc định" của Windows; đặt lại cài đặt về mặc định.
- **Xóa dữ liệu theo khoảng thời gian**: lịch sử và tải xuống, theo 1 giờ / 24 giờ / 7 ngày / toàn bộ.
- **Trang tab mới** mới: lời chào, ô tìm kiếm lớn, lưới liên kết nhanh lấy từ dấu trang rồi đến lịch sử.
- **Menu ⋮** kiểu Cốc Cốc: cột phím tắt, hàng thu phóng, hàng hồ sơ (chưa có tài khoản), chuyển tab dọc/ngang, thoát.
- **Tìm trong Cài đặt**: lọc theo nhãn hoặc từ khóa, không cần dấu tiếng Việt.

### Thay đổi
- **Cài đặt** chuyển sang bố cục hai cột: mục lục bên trái, nội dung bên phải.
- **Thanh địa chỉ** là pill cố định cao 34 px, không co giãn khi bấm vào.
- **Tab dọc** tinh chỉnh: vạch accent cho tab đang chọn; nút ghim chỉ hiện khi rê chuột.
- **Ô địa chỉ** để trống ở tab mới thay vì hiện `about:blank`.
- **Giao diện** tôn trọng thiết lập giảm chuyển động của Windows.
- **Phụ thuộc**: nâng `rusqlite` từ 0.32 lên 0.43 để xử lý RUSTSEC-2026-0459.
- **CI**: lỗi TypeScript hiện thành annotation và đưa 60 dòng cuối vào Summary, giống các bước Rust.

### Gỡ bỏ
- **Bộ chọn công cụ tìm kiếm** trên trang tab mới. Cấu hình công cụ tìm kiếm chuyển hẳn vào Cài đặt.

### Sửa
- **Bảo mật IPC**: lệnh `browser_command` chỉ chấp nhận gọi từ webview thanh công cụ (`toolbar`), kiểm tra ở phía Rust. Trước đó, do ACL không áp dụng với lệnh tùy biến ở origin cục bộ, trang chạy ở origin của chính app có thể gọi được mọi lệnh, kể cả kho mật khẩu.
- **Chế độ riêng tư** không còn ghi phiên tab (URL và tiêu đề) vào CSDL qua vòng lưu tự động 30 giây.
- **Quyền trang web**: không làm mất lời hỏi đang chờ khi trả lời hoặc hủy.
- **Lọc thẩm mỹ**: sửa kiểu gọi API `webview2-com` cho `ExecuteScript` và `NavigationCompleted`.
- **Chặn quảng cáo theo tên miền**: xác định registrable domain theo Public Suffix List, thay cho cách đoán cũ (sai với `co.uk`, `com.vn`).
- **Biên dịch trên CI**: sửa lỗi quyền trang web không biên dịch được và các cảnh báo clippy.
- **Khiên chặn** và trạng thái tắt hiển thị đúng khi trang không có tên miền.
- **Thu phóng**: hàng thu phóng không còn bị lỗi kiểu khi kiểm tra TypeScript.
- **Biểu tượng Panel**: khôi phục import bị thiếu.
- **Build release** không còn lỗi khi chưa có khóa ký cập nhật: tắt sinh artifact cập nhật nếu không có khóa; chỉ bật khi có cả khóa công khai và khóa bí mật.
- **Bố cục tab dọc**: vùng nội dung và webview thanh công cụ tính theo chế độ dọc/ngang. Chưa kiểm chứng trên Windows.

## 0.0.3 — 2026-11-19
### Thêm
- Tab dọc: mục Cài đặt "Bố cục tab và workspace" chuyển thanh công cụ thành cột trái 260 px, tab và thanh địa chỉ xếp dọc, nội dung dịch sang phải.
- Chia màn hình: hai tab cạnh nhau, có khe 4 px; mở bằng nút chia trên thanh công cụ (chọn ô phải trong danh sách tab) hoặc nút chia ở từng hàng tab. Bấm tab đang ở ô phải để hoán đổi hai ô.
- Workspace: thư mục dữ liệu WebView2 riêng theo tên workspace (`WebviewBuilder::data_directory`), tên chỉ gồm chữ, số, `-`, `_` (tối đa 24 ký tự). Đổi workspace tải lại tab đang mở. Chưa kiểm chứng runtime trên Windows.

## 0.0.2 — 2026-11-19
### Thêm
- Tab: thanh địa chỉ, điều hướng, ghim tab, nhóm tab, tìm tab.
- Dữ liệu: dấu trang, lịch sử, cài đặt, phiên (khôi phục khi mở lại, lưu mỗi 30 giây).
- Tải xuống: danh sách, không ghi đè file.
- Riêng tư: không ghi lịch sử; xóa dữ liệu duyệt web.
- Danh sách đọc.
- Chẩn đoán và nhật ký `bytwina.log`.
- Chặn popup theo danh sách tối thiểu.
- Giao diện mới: thanh công cụ hai hàng, tab dạng viên, omnibox, trạng thái rỗng cho từng bảng, icon SVG thay emoji; theme sáng/tối dùng chung một hệ biến CSS.
- Logo thương hiệu cho giao diện, cửa sổ và bộ cài (ICO 16–256 px, nền thẻ trắng để mark đen rõ trên thanh tác vụ tối).
- `preview.html` + `src/preview.tsx`: xem trước giao diện trong trình duyệt thường bằng IPC giả lập (chỉ dùng khi phát triển).
- Giao diện theo token Chrome (ADR-014): dải tab `#D3E3FD`, tab đang chọn trắng bo hai góc trên 10 px, vách ngăn giữa tab, thanh tiến độ khi đang tải, omnibox pill nở thành ô chữ nhật có viền xanh `#0B57D0` khi gõ; chia lại hai hàng 40 + 56 px.
- Menu `⋮` kiểu Chrome gom lịch sử, danh sách đọc, tải xuống, từ điển, chế độ riêng tư, cài đặt; sao đánh dấu và nút thêm vào danh sách đọc chuyển vào trong ô địa chỉ.
- Chặn quảng cáo (ADR-015, bước chặn mạng): engine `adblock` 0.13, tải EasyList + EasyPrivacy + uBlock Filters/Privacy + ABPVN lúc chạy, cache `.txt` và engine đã serialize trong `app_data/filters`; các lệnh `adblock_status/set/site/update/reload`; mục Cài đặt có bật tắt, số danh sách, số request đã chặn và nút cập nhật. Thay cho danh sách chặn popup cứng trước đây.
- Trang Cài đặt chiếm toàn bộ vùng dưới thanh công cụ, có mục lục bên trái (Chung, Giao diện, Chặn quảng cáo, Quyền riêng tư, Tải xuống, Giới thiệu) và cuộn tới từng nhóm, thay cho thẻ nổi 430 px.
- Cài đặt: công cụ tìm kiếm (DuckDuckGo, Google, Bing, Brave), hành vi khi khởi động (mở lại tab / trang chủ / trang trống), thư mục tải xuống tùy chọn, phóng to trang 50–200%, chủ đề sáng/tối/theo hệ thống, xóa cookie và dữ liệu khi thoát, tab ngủ sau 5/15/30 phút rảnh.
- Tra từ điển: panel mở Wiktionary tiếng Anh hoặc tiếng Việt trong tab mới (dịch vụ bên ngoài).
- Chế độ riêng tư dùng `incognito` cho tab mở sau khi bật (cần WebView2 ≥ 101.0.1210.39).

### Sửa
- CSDL: `migrate()` ghi phiên bản trước khi tạo bảng nên các bảng không bao giờ được tạo; đã đổi thứ tự.
- Clippy: bỏ `.clone()` thừa, `filter().next_back()` → `rfind`, bỏ `let` thừa khi trả kết quả, sửa doc list trong `navigation.rs`.
- Bộ chặn: `load()` bỏ cache engine khi có `.txt` mới hơn, nên danh sách người dùng tự đặt vào thư mục có hiệu lực ở lần mở trình duyệt sau mà không cần bấm "Tải lại".
- Bảng nổi (dấu trang, lịch sử, cài đặt…) bị cắt vì chỉ cao 96 px: mở bảng thì nới webview toolbar phủ cửa sổ và ẩn webview nội dung, đóng thì trả lại bố cục; bảng không còn bị giới hạn chiều cao.
- Cài đặt chuyển từ style inline sang lớp CSS dùng chung; thêm thông báo trạng thái rỗng, nút xóa nguy hiểm và chẩn đoán dạng bảng.
- Tab mới (＋ hoặc Ctrl+T) được kích hoạt ngay; con trỏ vào ô địa chỉ.
- Đóng tab cuối cùng tự mở tab trống thay vì để cửa sổ rỗng.
- Đóng tab đang hoạt động chọn tab kề theo thứ tự hiển thị (đúng cả khi có tab ghim).
- Phiên làm việc lưu cả trạng thái ghim và tên nhóm; DB bản cũ tự nâng cấp lên schema v2.
- Bật/tắt chế độ riêng tư nạp lại các tab để dùng profile InPrivate, không tiếp tục dùng cookie của profile thường.
- Popup hợp lệ mở thành tab nền (hàng đợi tối đa 16); bỏ cơ chế "giữ Ctrl" vốn không có cách báo từ trang.
- Nhập `localhost:3000` hoặc `host:port` mở đúng URL thay vì tìm kiếm.
- Tìm trong lịch sử chờ 250 ms sau khi ngừng gõ, không truy vấn DB mỗi phím.
- CI: thêm `package-lock.json`, `Cargo.lock`, `.gitignore`; bộ cài NSIS khai báo icon.
- Viền dưới thanh công cụ dùng `border-bottom` nên 1 px bị trừ vào 96 px đã chia, hàng dưới bị cắt; đổi thành `box-shadow inset`.
- Tab ghim 76 px làm nút ghim/đóng tràn khỏi tab và mất vùng bấm; bỏ hiển thị tiêu đề và chấm nhóm tab khi ghim.
- Chủ đề tối: chữ trắng trên nền nút accent xanh nhạt (tương phản ~1.5:1) và núm checkbox trắng; chuyển sang biến `--accent-text`.
- Ô địa chỉ: bấm sao hai lần gọi `bookmark_add` lặp, ghi đè tiêu đề/thư mục đã lưu (lệnh này là UPSERT theo URL); chuyển thành bỏ qua khi đã lưu và thêm `.catch`.
- `preview.tsx` mở bảng không còn dò theo `title` (nút đã đổi chỗ) mà theo thuộc tính `data-panel`, tự mở menu `⋮` trước với bảng nằm trong menu.
- Tối ưu đường nóng (ADR-016, chưa có số đo): `Tab.label` tạo một lần; bố cục/ẩn tab/phóng to dùng `created_labels()` thay vì `snapshot()` sao chép URL + tiêu đề mọi tab; `layout()` tính một lần và bỏ sự kiện resize trùng; vòng 30 giây chỉ gửi trạng thái khi có tab ngủ; bộ chặn bỏ soát tên miền khi không có ngoại lệ và so sánh không cấp phát.
- Bản release bật `strip = true`; thêm feature `alloc-mimalloc` (mặc định tắt) và workflow `benchmarks.yml` chạy micro-probe theo lịch, in số vào Summary để so sánh bộ cấp phát.
- CSDL: `get_setting` đọc từ bộ nhớ cache thay vì mỗi lần lấy khóa connection; tìm lịch sử khi để trống ô tìm kiếm dùng chỉ mục thay vì quét cả bảng; không ghi trùng lịch sử khi reload; vòng tự động lưu phiên bỏ qua khi danh sách tab không đổi; lỗi pragma WAL không còn tắt toàn bộ CSDL.

### Biết trước (chưa sửa)
- Trang http không mã hóa bị chặn (ADR-011).
- Chế độ riêng tư chưa tách dữ liệu hồ sơ trên đĩa (WebView2 dùng chung user data folder).
- Reader mode và ký số: chưa có.
- Chặn quảng cáo mới ở mức network và lọc thẩm mỹ cơ bản; chưa có scriptlet, chưa `:has()`, luật chung (không kèm tên miền) chưa khớp đầy đủ.
- Danh sách lọc tải lúc chạy: mở trình duyệt lần đầu (hoặc khi mất mạng) thì engine còn trống, bộ đếm hiện 0 cho tới khi cập nhật xong.
- Tab dọc, chia màn hình, workspace: logic đã có nhưng chưa kiểm chứng đầy đủ trên Windows.
- Bản 0.0.4 chưa được kiểm chứng biên dịch và chạy thử trên Windows trong phiên làm việc này; xem kết quả CI.
