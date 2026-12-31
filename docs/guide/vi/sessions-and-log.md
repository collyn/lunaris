# Phiên đang mở và nhật ký

Xem ai đang kết nối tới một máy, kết thúc một phiên, và tra lại ai đã làm gì. Phần đăng nhập và nhật ký dành cho quản trị viên, trên trang web của server.

## Xem ai đang kết nối tới một máy

Trên trang web, khi đang trong phiên với máy đó:

1. Mở **Thêm** trên thanh công cụ, rồi **Cài đặt phiên…**.
2. Chọn **Phiên kết nối**.

![Các phiên trên một máy, trên trang web](../images/sessions-and-log-sessions-vi.webp)

Trong ứng dụng, mở menu **Thêm** trên thanh công cụ và chọn **Phiên kết nối**.

![Các phiên trên một máy, trong ứng dụng](../images/sessions-and-log-app-sessions-vi.webp)

Mọi người đang kết nối tới máy đều thấy tên nhau. Chỉ quản trị viên và chủ máy của nhóm mới thấy địa chỉ và kết thúc được phiên của người khác.

## Kết thúc một phiên

- Trên trang web, bấm **Kết thúc** cạnh tên người đó và xác nhận.
- Trong ứng dụng, bấm **Kết thúc** hai lần.

Người đó sẽ thấy dòng **Chủ máy hoặc quản trị viên đã kết thúc phiên này.** Họ vẫn kết nối lại được. Muốn chặn hẳn, hãy đưa họ ra khỏi nhóm hoặc khoá tài khoản: xem [Người dùng, nhóm và quyền](users-and-groups.md).

Nếu bạn ngồi ngay ở máy đó, mở ứng dụng Lunaris: **Máy này**, **Đang kết nối**, **Ngắt**. Xem [Máy này: ai được kết nối](this-computer.md).

## Xem mọi người đang đăng nhập ở đâu

1. Mở **Quản trị**, rồi **Người dùng**.
2. Kéo xuống phần **Phiên đăng nhập**.
3. Muốn xem một người, chọn tài khoản đó thay cho **Mọi tài khoản**.

![Mỗi tài khoản đang đăng nhập ở đâu](../images/sessions-and-log-sign-ins-vi.webp)

**Thiết bị mới** đánh dấu trình duyệt hoặc nơi mà tài khoản dùng lần đầu. **Đăng xuất** đăng xuất thiết bị đó ngay và kết thúc các phiên của nó.

## Tra cứu trong nhật ký

1. Mở **Quản trị**, rồi **Nhật ký truy cập**.
2. Thu hẹp danh sách bằng các bộ lọc.
3. Bấm **Xem cũ hơn** ở cuối danh sách để xem thêm.

![Nhật ký truy cập: 1 việc gì, 2 ai, 3 máy nào, 4 khi nào, 5 xuất file](../images/sessions-and-log-log-vi.webp)

| Bộ lọc | Bạn chọn gì |
|---|---|
| **Hiện** (1) | **Tất cả**, **Phiên và file**, **Đăng nhập**, **Đăng nhập thất bại** hoặc **Thay đổi của quản trị viên** |
| **Người dùng** (2) | Một người hoặc mọi người |
| **Máy tính** (3) | Một máy hoặc tất cả |
| **Khoảng thời gian** (4) | **24 giờ qua**, **7 ngày qua**, **30 ngày qua** hoặc **Toàn bộ đang lưu** |

**Xuất CSV** (5) lưu danh sách thành file mở được bằng Excel và các chương trình tương tự.

Nhiều lần đăng nhập thất bại liên tiếp từ một địa chỉ lạ nghĩa là có người đang dò mật khẩu. [Xác thực hai bước](account-security.md) giúp chống lại việc này.

## Nhật ký ghi gì và không ghi gì

- Có ghi: đăng nhập, các phiên và thời lượng, việc chuyển file, liên kết mời, và những gì quản trị viên đã thay đổi.
- Không bao giờ ghi: nội dung trò chuyện và bộ nhớ tạm.
- Không có: các kết nối không đi qua server này, tức là kết nối trực tiếp trong mạng nội bộ và kết nối bằng ID.

## Nhật ký được lưu bao lâu

Ở cuối trang, nhập số ngày tại **Lưu nhật ký trong** và bấm **Lưu**. Mặc định là 180 ngày; có thể đặt từ 1 đến 3650. Các mục cũ hơn được tự động xoá.

![Thời gian lưu nhật ký](../images/sessions-and-log-keep-vi.webp)
