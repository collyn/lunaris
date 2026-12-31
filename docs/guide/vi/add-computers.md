# Thêm máy tính

Đưa một máy vào danh sách của server để bạn và những người bạn chọn dùng được nó. Chỉ quản trị viên mới thêm được máy.

## Thêm máy bằng link

1. Trên trang web của server, ở mục **Thiết bị**, bấm **Thêm máy**.

   ![Cửa sổ Thêm máy trên trang web](../images/add-computers-web-private-vi.webp)

2. Cho biết máy đó đang ở đâu: **Private** (1) hay **Public** (2), xem bên dưới.
3. Bấm **Sao chép** (3). Mở link **trên máy cần thêm**, hoặc gửi cho người ngồi ở máy đó.
4. Trên máy đó, làm theo trang mà link mở ra.
5. Để ý dòng **Đang chờ máy mới…** (4): khi xong, dòng này đổi thành **Đã thêm:** kèm tên máy.

Link thêm được một máy và dùng được trong 24 giờ.

> **Cảnh báo:** ai có link đều thêm được máy vào server của bạn. Chỉ gửi cho đúng người.

### Private hay Public?

| Lựa chọn | Khi nào | Cần biết |
|---|---|---|
| **Private** | Máy ở cùng mạng với server: cùng Wi-Fi, cùng văn phòng hoặc cùng VPN. | Trình duyệt ở máy đó có thể cảnh báo chứng chỉ, vì chứng chỉ do server tự tạo. Chọn **Nâng cao** rồi tiếp tục. |
| **Public** | Máy ở nơi khác. | Cần bật [truy cập từ xa](remote-access.md). Nếu chưa bật, ở đây có nút **Bật truy cập từ xa**. |

![Link cho máy ở nơi khác](../images/add-computers-web-public-vi.webp)

Nếu server có nhiều địa chỉ, mục **Địa chỉ server mà máy kia vào được** cho bạn chọn địa chỉ mà máy kia tới được.

## Trên máy cần thêm

Trang hiện các bước đúng với hệ điều hành của máy mở nó. Hãy mở trên chính máy tính đó, không phải trên điện thoại.

![Trang mà link mở ra trên Windows](../images/add-computers-link-windows-vi.webp)

**Windows**

1. Bấm **Tải Lunaris Agent** rồi mở file vừa tải.
2. Windows hỏi thì bấm **Có**, sau đó bấm **Next** cho tới **Finish**. Nếu Windows báo đã bảo vệ máy tính: bấm **Thông tin bổ sung** rồi **Vẫn chạy**.

Máy tự tham gia: file này đã biết sẵn server của bạn.

**Mac**

1. Tải Lunaris: một nút cho Mac chip Apple, một nút cho chip Intel.
2. Mở file và kéo Lunaris vào thư mục Ứng dụng.
3. Sao chép mã tham gia trên trang, rồi [dùng mã trong Lunaris](#bằng-mã-tham-gia).
4. macOS xin quyền ghi màn hình và điều khiển máy. Hãy cho phép cả hai, nếu không sẽ không ai xem hay dùng được máy.

**Linux**

1. Tải file `.deb` (Ubuntu, Mint, Debian) hoặc AppImage rồi cài.
2. Sao chép mã tham gia trên trang, rồi [dùng mã trong Lunaris](#bằng-mã-tham-gia).

## Trong ứng dụng

Khi đã đăng nhập bằng tài khoản quản trị, bấm **+** (**Thêm máy**) phía trên danh sách. Cửa sổ này dùng giống trên trang web.

![Thêm máy trong ứng dụng](../images/add-computers-app-form-vi.webp)

1. **Private:** cùng mạng hoặc cùng VPN với server.
2. **Public:** ở nơi khác.
3. **Sao chép** link.
4. **Máy đã có Lunaris? Thêm bằng địa chỉ**, xem [bên dưới](#bằng-địa-chỉ).

Các loại máy khác nằm ở bên trái: [RustDesk, Sunshine, RDP và VNC](other-computers.md).

## Bằng mã tham gia

Dành cho máy đã có Lunaris.

1. Trên trang web: **Thêm máy → Cách khác: thêm nhiều máy, lệnh cài đặt, mã tham gia**. Sao chép mã ở mục **Máy đó đã có Lunaris agent?** Mã bắt đầu bằng `LJ1.`
2. Trên máy kia, mở Lunaris → **Máy này** rồi bấm **Thêm vào máy chủ**.
3. Bấm **Dùng mã tham gia**, dán mã rồi bấm **Kết nối**.

   ![Dán mã tham gia ở trang Máy này](../images/add-computers-app-join-code-vi.webp)

Không dùng mã thì ở đó bạn cũng có thể gõ địa chỉ server cùng tên và mật khẩu của một quản trị viên.

## Nhiều máy, hoặc bằng lệnh

Mở **Cách khác: thêm nhiều máy, lệnh cài đặt, mã tham gia**.

![Các cách khác để thêm máy](../images/add-computers-web-other-ways-vi.webp)

1. **Số máy link này thêm được:** 1, 5, 10 hoặc **Không giới hạn**. Chọn số khác thì có link mới.
2. **Chạy lệnh này trên máy cần thêm:** một lệnh cho Linux, Windows hoặc macOS, vừa cài Lunaris vừa nối máy vào server. Tiện cho máy không có màn hình.
3. Mã tham gia.

Các link và lệnh đã phát ra nằm ở **Quản trị → Mã cài đặt**. Ở đó bạn có thể **Gia hạn**, hoặc **Thu hồi** để không ai dùng được nữa. Những máy đã tham gia vẫn còn.

## Bằng địa chỉ

Server cũng có thể tự gọi tới máy, thay vì máy gọi tới server. Cách này dành cho máy có địa chỉ cố định mà server tới được.

1. Trên máy đó, bật kết nối trực tiếp rồi xem địa chỉ và mật khẩu:

   ```bash
   lunaris-agent set direct on
   lunaris-agent status --show-password
   ```

   Sau đó khởi động lại agent, xem [Dòng lệnh](command-line.md#khởi-động-lại-agent).
2. Trong **Thêm máy**, bấm **Máy đã có Lunaris? Thêm bằng địa chỉ**.
3. Điền **Địa chỉ** và **Mật khẩu**, rồi bấm **Thêm**.

   ![Thêm máy bằng địa chỉ trong ứng dụng](../images/add-computers-app-address-vi.webp)

Nếu không có mật khẩu, người ngồi ở máy đó được hỏi mỗi lần có kết nối. Khi đó danh sách trên trang web ghi **Chấp nhận tại máy**.

Muốn đổi địa chỉ sau này: menu **⋯** của máy → **Sửa địa chỉ và mật khẩu**.

## Hỏi trước khi có người kết nối

Máy trên server cho mọi người có quyền dùng vào ngay, không hỏi. Nếu có người ngồi ở máy và bạn muốn hỏi họ trước:

1. Trên trang web, mở menu **⋯** của máy → **Cài đặt máy tính**.
2. Đặt **Phiên qua máy chủ này** thành **Hỏi trên máy tính**.

Ai được dùng máy nào thì đặt bằng nhóm: [Người dùng, nhóm và quyền](users-and-groups.md).

## Xoá máy

![Menu của một máy trên trang web](../images/add-computers-web-menu-vi.webp)

- **Trên trang web:** menu **⋯** của máy → **Xoá** → **Xoá**.
- **Trong ứng dụng:** menu của máy → **Xoá khỏi server…**
- **Ngay trên máy đó:** Lunaris → **Máy này → Rời máy chủ**.

Các phiên đang mở với máy đó kết thúc. Lunaris vẫn còn cài trên máy; muốn gỡ luôn, xem [Cài đặt, cập nhật, gỡ bỏ](install.md).

## Nếu chưa được

- **Link này không còn dùng được.** Link đã quá 24 giờ, đã được dùng hoặc đã bị thu hồi. Bấm **Thêm máy** để có link mới.
- **Máy kia không mở được link.** Với **Private**, hai máy phải cùng mạng. Nếu không, dùng **Public**.
- **Link bắt đầu bằng localhost.** Bạn đang mở trang trên chính server. Hãy mở trang bằng địa chỉ mạng của server rồi lấy link ở đó.
- **Máy được cài lại và cứ ngoại tuyến.** Mở menu **⋯** của máy → **Đặt lại khoá của máy**: server sẽ nhận lại máy.
