# Đăng nhập vào server

Hãy đăng nhập khi bạn hoặc công ty bạn có server Lunaris. Các máy trên server sẽ hiện trong danh sách, và bạn kết nối tới chúng mà không cần gõ mật khẩu của từng máy. Nếu chỉ [kết nối bằng ID](connect-by-id.md) thì không cần đăng nhập.

## Đăng nhập từ ứng dụng

1. Ở trang **Kết nối**, bấm **Đăng nhập server**.

   ![Nút đăng nhập server](../images/sign-in-app-start-vi.webp)

2. Điền vào ô đăng nhập (các số nằm trong hình).

   ![Ô đăng nhập của ứng dụng](../images/sign-in-app-form-vi.webp)

3. Các máy trên server hiện ra dưới mục **Máy tính**.

Các phần của ô đăng nhập:

1. **Server:** địa chỉ trang web Lunaris của bạn, ví dụ `192.168.1.10:8090`.
2. Tên đăng nhập và mật khẩu.
3. **Đăng nhập**.
4. **Dùng trình duyệt:** đăng nhập mà không phải gõ mật khẩu ở đây.
5. **Dùng mã:** xác nhận đăng nhập trên một thiết bị khác.

Đóng ứng dụng rồi mở lại, bạn vẫn còn đăng nhập. Mỗi lần đăng nhập có hiệu lực 7 ngày, sau đó bạn cần đăng nhập lại.

## Mã xác thực hai bước

Nếu tài khoản của bạn bật xác thực hai bước, ứng dụng sẽ hỏi thêm một mã sau mật khẩu. Nhập mã 6 chữ số trong ứng dụng xác thực, hoặc một mã khôi phục, rồi bấm **Xác minh**. Cách bật xác thực hai bước có ở trang [Tài khoản và xác thực hai bước](account-security.md).

![Ứng dụng hỏi mã xác thực hai bước](../images/sign-in-app-two-step-vi.webp)

## Đăng nhập bằng trình duyệt

Đây là cách nhanh nhất khi trình duyệt của bạn đã đăng nhập server.

1. Gõ địa chỉ server rồi bấm **Dùng trình duyệt**.
2. Trình duyệt mở trang web của server. Nếu chưa đăng nhập ở đó, hãy đăng nhập.
3. Kiểm tra trang web hiện đúng mã như trong ứng dụng, rồi bấm **Đồng ý** trên trang đó.

![Ứng dụng đang chờ đồng ý trong trình duyệt](../images/sign-in-app-browser-vi.webp)

Nếu trang web không mở ra, bấm **Mở lại trình duyệt**.

## Đăng nhập bằng thiết bị khác

**Dùng mã** hiện một mã QR và một mã 8 chữ cái trong ứng dụng. Hãy đồng ý mã đó trên điện thoại hoặc máy tính đã đăng nhập cùng server: xem [Đồng ý cho thiết bị khác](#đồng-ý-cho-thiết-bị-khác). Mỗi mã dùng được trong 5 phút.

## Các câu hỏi về server

### Đây có phải máy chủ của bạn không?

Server không có tên miền thường dùng chứng chỉ tự tạo. Ứng dụng không tự kiểm tra được chứng chỉ này nên hỏi bạn trước khi gửi bất cứ thứ gì.

![Ứng dụng hỏi có tin cậy chứng chỉ của server không](../images/sign-in-app-certificate-vi.webp)

1. So dấu vân tay này với dấu vân tay mà trình duyệt hiện cho chứng chỉ của trang web server, hoặc hỏi quản trị viên.
2. Nếu giống nhau, bấm **Tin cậy máy chủ này**. Nếu khác, bấm **Huỷ**.

Ứng dụng sẽ nhớ chứng chỉ này. Nếu sau này server đưa ra chứng chỉ khác, bạn sẽ được hỏi lại.

### Kết nối này không được mã hoá

Thông báo này hiện khi ứng dụng chỉ tìm thấy server qua HTTP thường. Khi đó, người khác trong mạng có thể đọc được mật khẩu và nội dung phiên của bạn.

![Ứng dụng báo kết nối không được mã hoá](../images/sign-in-app-not-encrypted-vi.webp)

Chỉ bấm **Đăng nhập không mã hoá** khi bạn ở trong mạng đáng tin, ví dụ mạng ở nhà. Nếu không, bấm **Huỷ** rồi gõ địa chỉ `https://` của server.

> **Cảnh báo:** nếu bạn tự gõ địa chỉ bắt đầu bằng `http://`, ứng dụng sẽ không hỏi câu này.

## Đăng nhập trên trang web

Mở địa chỉ của server trong trình duyệt, gõ tên đăng nhập và mật khẩu, rồi bấm **Đăng nhập**.

![Ô đăng nhập trên trang web](../images/sign-in-web-form-vi.webp)

Nếu tài khoản bật xác thực hai bước, hãy nhập mã trong ứng dụng xác thực. Nếu không có điện thoại bên cạnh, bấm **Dùng mã khôi phục**.

### Đăng nhập bằng mã QR

Cách này tiện khi thiết bị khó gõ mật khẩu, hoặc không phải máy của bạn.

1. Ở trang đăng nhập, bấm **Đăng nhập bằng mã QR hoặc mã**.
2. Quét mã QR bằng điện thoại đã đăng nhập cùng server. Bạn cũng có thể gõ mã trên thiết bị đó như hướng dẫn bên dưới.
3. Bấm đồng ý trên điện thoại. Trang web sẽ tự đăng nhập.

![Mã QR trên trang đăng nhập](../images/sign-in-web-code-vi.webp)

### Đồng ý cho thiết bị khác

1. Trên trang web đã đăng nhập, bấm **Đăng nhập thiết bị khác** (số 1).

   ![Các nút ở đầu trang web](../images/sign-in-web-top-vi.webp)

2. Gõ mã đang hiện trên thiết bị kia rồi bấm **Tiếp tục**. Nếu đã quét mã QR thì không cần hai bước này.
3. Kiểm tra mã và thiết bị, rồi bấm **Đồng ý**. Nếu bạn không yêu cầu đăng nhập, bấm **Từ chối**.

   ![Câu hỏi trước khi cho thiết bị khác đăng nhập](../images/sign-in-web-approve-vi.webp)

> **Cảnh báo:** thiết bị kia sẽ đăng nhập bằng tài khoản của bạn. Chỉ đồng ý khi bạn đang ở ngay trước thiết bị đó, đừng bao giờ đồng ý một mã do người khác gửi.

### Có đăng nhập mới vào tài khoản của bạn

Trang web báo cho bạn khi có người đăng nhập tài khoản của bạn từ một trình duyệt và mạng chưa từng thấy. Bấm **Đó là tôi**, hoặc **Không phải tôi: đăng xuất nó**.

## Đăng xuất

- **Trong ứng dụng:** bấm **Đăng xuất**, nút cuối cùng trên hàng **Máy tính**. Danh sách khi đó chỉ còn các máy bạn kết nối bằng ID.
- **Trên trang web:** bấm **Đăng xuất** ở góc trên bên phải (số 2 trong hình trên).

## Nếu không được

| Thông báo | Cách xử lý |
|---|---|
| **Không kết nối được tới máy chủ. Hãy kiểm tra địa chỉ và mạng.** | Mở thử địa chỉ đó trong trình duyệt. Nếu cũng không được thì server đang tắt hoặc bạn đang ở ngoài mạng của server. Xem [Truy cập từ bên ngoài](remote-access.md) |
| **Không có máy chủ Lunaris nào trả lời ở địa chỉ này.** | Ở địa chỉ đó là một dịch vụ khác. Kiểm tra lại địa chỉ và cổng |
| **Máy chủ này chưa có tài khoản nào…** | Mở trang web của server và [thiết lập](server-setup.md) trước |
| **Sai tên đăng nhập hoặc mật khẩu.** | Kiểm tra lại cả hai. Quản trị viên có thể đặt mật khẩu mới cho bạn |
| **Sai mã.** | Chờ mã kế tiếp, và kiểm tra đồng hồ điện thoại có đúng giờ không |
| **Thử quá nhiều lần. Hãy thử lại sau vài phút.** | Chờ vài phút rồi thử lại |
| **Mã đã hết hạn.** | Bấm **Lấy mã mới** |
| **Phiên đăng nhập đã kết thúc. Hãy đăng nhập lại.** | Lần đăng nhập trước đã hết hạn hoặc bị kết thúc. Hãy đăng nhập lại |

## Chi tiết kỹ thuật

Khi bạn gõ địa chỉ không có `https://`, ứng dụng thử HTTPS trước, sau đó mới tới HTTP thường. Nếu không ghi cổng, ứng dụng thử lần lượt cổng HTTPS thông thường, 8443 (HTTPS), 8090 (HTTP) và cổng HTTP thông thường. Thông tin về cổng và chứng chỉ có trong [docs/server.md](https://github.com/collyn/lunaris/blob/main/docs/server.md).
