# Hướng dẫn sử dụng (bản thử)

- **Mở trang:** gõ địa chỉ hoặc từ khóa vào ô địa chỉ, nhấn Enter. `localhost:3000` và `host:port` được hiểu là địa chỉ, không phải từ khóa.
- **Tab:** ＋ để mở tab mới (tab mới được mở ngay và con trỏ vào ô địa chỉ); × để đóng; 📌 để ghim (tab ghim nằm đầu).
- **Nhóm tab:** gõ tên nhóm vào ô "Nhóm tab" khi đang ở tab đó, nhấn Enter. Ghim và nhóm được khôi phục khi mở lại.
- **Tìm tab:** nút ⊞.
- **Lưu trang:** ☆ (dấu trang), 🔖 (danh sách đọc).
- **Tải xuống:** file tải về nằm trong thư mục Downloads; xem danh sách bằng nút ⤓.
  Mục đang tải có thanh tiến độ, số byte và nút **Huỷ**; mục đã xong có **Mở tệp** và **Thư mục**.
- **Riêng tư:** nút 🕶 để bật/tắt. Khi bật, các tab được nạp lại bằng profile InPrivate và không ghi lịch sử; trạng thái tạm của trang (vị trí cuộn) mất.
- **Popup:** link mở tab mới bằng `target=_blank` sẽ thành tab nền, tối đa 16 tab mỗi lượt.
- **Xóa dữ liệu:** Cài đặt ⚙ → "Xóa dữ liệu duyệt web".
- **Sao lưu:** Cài đặt ⚙ → Sao lưu: tạo bản sao CSDL, mở thư mục chứa bản sao, khôi phục
  (áp dụng ở lần khởi động sau), xoá bản sao.
- **Origin HTTP đã nhớ:** Cài đặt ⚙ → HTTP liệt kê các origin đã cho phép; bấm **Gỡ** để
  lần sau phải hỏi lại.
- **Chặn quảng cáo:** Cài đặt ⚙ → Chặn quảng cáo: bật/tắt cả bộ lọc, tắt/bật từng danh sách
  (EasyList, ABPVN…), xem mốc cập nhật, mở thư mục danh sách để thả thêm tệp .txt, và
  nhập luật riêng. Bộ lọc có sẵn vài scriptlet chống phát hiện quảng cáo (`##+js(...)`), chạy sau
  khi trang tải xong. Bảng khiên trên thanh công cụ tắt chặn cho riêng trang đang mở.
- **Mở lại tab đã đóng:** Ctrl+Shift+T hoặc menu ⋮ → "Mở lại tab vừa đóng" (nhớ 10 tab gần nhất; chế độ riêng tư không nhớ).
- **Phím tắt:** Ctrl+T, Ctrl+Shift+T, Ctrl+L, Ctrl+R, Alt+←/→, Esc (dừng tải). Hoạt động cả khi tiêu điểm nằm trong trang: trang không nhận được phím tắt này (`AcceleratorKeyPressed`, ADR-017).

## Hạn chế hiện tại
- Trang `http://` không mã hóa (trừ localhost) bị chặn mặc định. Lần đầu mở một địa chỉ `http://` như vậy, app hỏi một lần cho mỗi origin `http://host[:port]`; chọn **Vẫn mở** thì trang mở, tick **Nhớ lựa chọn** thì lần sau không hỏi nữa (ADR-011, ADR-018).
- Cần WebView2 Runtime (thường có sẵn trên Windows 10/11).
