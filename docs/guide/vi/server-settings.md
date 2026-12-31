# Cài đặt và cập nhật server

Giữ server luôn mới, tạo bản sao lưu và đổi cổng. Tất cả nằm ở **Quản trị → Server** trên trang web của server, chỉ dành cho quản trị viên.

## Cập nhật server

Khi có phiên bản mới, quản trị viên thấy một thông báo trên trang web và một chấm ở mục **Quản trị**.

![Thông báo có phiên bản mới](../images/server-settings-notice-vi.webp)

1. Bấm **Cập nhật ngay** trên thông báo, hoặc mở **Quản trị → Server → Phiên bản & cập nhật**.

   ![Mục Phiên bản và cập nhật](../images/server-settings-version-vi.webp)

2. Bấm **Cập nhật ngay** và xác nhận. Server khởi động lại: ai đang kết nối bị ngắt trong giây lát, các máy tự nối lại.
3. Khi trang ghi **Đã cập nhật lên Lunaris** kèm số phiên bản, bấm **Tải lại trang** nếu có nút đó.

Sau đó hãy cập nhật cả các máy tính: [Quản lý máy từ xa](manage-computers.md).

Mỗi ngày server tìm bản mới một lần; bấm **Kiểm tra cập nhật** để tìm ngay. Server không bao giờ tự cập nhật khi bạn chưa bấm. Dấu **✕** trên thông báo ẩn nó tới phiên bản sau.

### Khi không có nút Cập nhật ngay

Không phải server nào cũng tự cập nhật được. Khi đó trang hiện **Cách cập nhật** với các bước đúng cho server của bạn.

| Server cài | Cách cập nhật |
|---|---|
| Windows; gói Linux cho Ubuntu và Debian; Linux cài từ ứng dụng hoặc bằng lệnh `install` | **Cập nhật ngay** trên trang |
| Docker | `docker compose pull`, rồi `docker compose up -d` |
| Synology, Package Center | **Update** trong Package Center |
| Mac | Tự cài phiên bản mới hơn |

## Sao lưu và khôi phục

Mở **Lưu trữ & sao lưu**.

![Mục Lưu trữ và sao lưu](../images/server-settings-backup-vi.webp)

**Tải bản sao lưu** lưu mọi thứ vào một file: tài khoản, máy tính, nhóm, cài đặt và khoá. Server vẫn chạy bình thường. Thỉnh thoảng nên làm, và nhất là trước khi chuyển server.

Để khôi phục:

1. Bấm **Chọn bản sao lưu…** và chọn file.
2. Bấm **Khôi phục**. Tài khoản, máy tính và khoá trở lại như trong bản sao lưu, mọi người đều bị đăng xuất.
3. Trên Linux và trong Docker, server tự khởi động lại. Nếu trang bảo bạn khởi động lại server, hãy [tắt rồi bật lại](#tắt-và-bật-server).
4. Đăng nhập bằng tài khoản có trong bản sao lưu.

Dữ liệu trước đó vẫn được giữ trong thư mục dữ liệu. Server không nhận bản sao lưu của một server mới hơn: hãy cập nhật server này trước.

> **Cảnh báo:** file này chứa khoá của server và mật khẩu đã mã hoá. Hãy cất ở nơi an toàn.

## Tắt và bật server

Trong ứng dụng, trên chính máy chạy server: **Máy này → Server trên máy này**.

![Công tắc của server trong ứng dụng](../images/server-setup-app-running-vi.webp)

Tắt là tắt hẳn: không ai đăng nhập được, ai đang kết nối qua nó bị ngắt, và khởi động lại máy nó vẫn tắt. Tài khoản, máy tính và cài đặt vẫn còn. **Mở trang web** mở trang của server.

Trên NAS Synology thì dùng Package Center; máy không có màn hình thì dùng [dòng lệnh](command-line.md#chạy-dừng-và-xem-server).

## Đổi cổng

Mở **Mạng**. Server có hai địa chỉ: một không có HTTPS (cổng 8090) và một có HTTPS (cổng 8443).

![Mục Mạng](../images/server-settings-network-vi.webp)

1. Gõ cổng mới rồi bấm **Lưu**.
2. Xác nhận. Nếu bạn đang mở trang bằng cổng cũ, trang chuyển sang cổng mới và bạn đăng nhập lại.

> **Cảnh báo:** máy tính và ứng dụng chỉ biết cổng cũ sẽ mất liên lạc với server cho tới khi có địa chỉ mới. Hãy đổi cổng trước khi thêm máy, hoặc giữ nguyên.

Nên để **Cổng HTTPS → Bật**. Không có HTTPS, trình duyệt không cho dùng tay cầm và bộ nhớ tạm trên trang, và các máy kết nối không được bảo vệ.

Với Docker, cổng được đặt ở nơi chạy container. Đổi xong không vào được nữa? Dùng [`lunaris-server reset-ports`](command-line.md#lunaris-server).

## HTTPS và chứng chỉ

Server mới tự tạo chứng chỉ cho mình. Kết nối được mã hoá, nhưng trình duyệt không biết chứng chỉ này nên cảnh báo một lần: chọn **Nâng cao** rồi tiếp tục.

Để không còn cảnh báo:

- cách dễ: [bật truy cập từ xa](remote-access.md). Địa chỉ bạn nhận được có chứng chỉ mà trình duyệt tin;
- nếu có tên miền riêng: đưa chứng chỉ của bạn cho server bằng hai cài đặt `LUNARIS_TLS_CERT` và `LUNARIS_TLS_KEY`, rồi khởi động lại server.

## Cổng kết nối của máy chủ

Phần này cho chính server kết nối tới máy RustDesk, Sunshine, RDP và VNC, nên bạn không cần một máy khác có Lunaris để đi qua. Nó không bao giờ hiện màn hình của server.

![Mục Cổng kết nối của máy chủ](../images/server-settings-gateway-vi.webp)

- **Trạng thái** ghi **Đang chạy** là dùng được. Nếu ghi máy chủ này chưa cài `lunaris-agent`, hãy cài thêm Lunaris trên máy đó.
- **Tắt** và **Bật** để tắt hoặc bật nó.

Cách thêm các máy này: [RustDesk, Sunshine, RDP và VNC](other-computers.md).

## Giới thiệu

Liên kết tới trang web, các bản phát hành, và nơi báo lỗi.

## Cài đặt trong file

Một số cài đặt không có trên trang: chứng chỉ của riêng bạn, cổng của bộ chuyển tiếp, tắt việc tìm bản mới. Chúng được ghi trong một file và có tác dụng sau khi khởi động lại server.

| Server | File |
|---|---|
| Linux | `/etc/lunaris/server.env` |
| Windows | `%ProgramData%\Lunaris\Server\server.env` |
| Mac | `/usr/local/etc/lunaris/server.env` |
| Docker | biến môi trường của container |

Danh sách đầy đủ: [các biến môi trường của server](https://github.com/collyn/lunaris/blob/main/docs/server.md#environment-variables) (tiếng Anh).
