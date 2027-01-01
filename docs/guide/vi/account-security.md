# Tài khoản và xác thực hai bước

Bảo vệ tài khoản của bạn trên server: thêm một mã từ điện thoại ngoài mật khẩu, và xem những thiết bị đang đăng nhập. Tất cả nằm trên trang web của server.

## Bật xác thực hai bước

Sau khi bật, người lấy được mật khẩu vẫn không vào được. Bạn cần một ứng dụng xác thực trên điện thoại, ví dụ Google Authenticator, Microsoft Authenticator hoặc Aegis. Trên màn hình, mục này có tên **Xác thực hai bước**.

1. Trên trang web, bấm hình chiếc khiên ở góc trên bên phải (2).

   ![Góc trên bên phải: 1 đăng nhập thiết bị khác, 2 bảo mật tài khoản, 3 đăng xuất](../images/account-security-where-vi.webp)

2. Nhập mật khẩu của bạn và bấm **Bật**.

   ![Bảo mật tài khoản, xác thực hai bước đang tắt](../images/account-security-off-vi.webp)

3. Trong ứng dụng xác thực, thêm một tài khoản và quét mã QR (1). Nếu không quét được, nhập khoá (2) vào ứng dụng.
4. Nhập mã 6 chữ số ứng dụng đang hiện (3) và bấm **Bật**.

   ![Thiết lập: 1 mã QR, 2 khoá, 3 mã từ ứng dụng](../images/account-security-setup-vi.webp)

5. Lưu các mã khôi phục: bấm **Sao chép** hoặc **Tải về .txt**, rồi bấm **Tôi đã lưu**.

   ![Các mã khôi phục, chỉ hiện một lần](../images/account-security-codes-vi.webp)

> **Cảnh báo:** Các mã khôi phục chỉ hiện một lần. Hãy cất ở chỗ khác, đừng để trong chính điện thoại đó, ví dụ in ra giấy.

Từ giờ, khi đăng nhập trên trang web hay trong ứng dụng Lunaris, sau mật khẩu bạn sẽ được hỏi mã từ ứng dụng xác thực.

## Khi không có điện thoại

1. Đăng nhập bằng tên và mật khẩu.
2. Ở chỗ hỏi mã, bấm **Dùng mã khôi phục**.
3. Nhập một mã khôi phục.

Mỗi mã khôi phục dùng được một lần. Khi sắp hết, hãy tạo mã mới: bấm hình chiếc khiên, rồi **Tạo mã khôi phục mới**. Các mã cũ sẽ hết tác dụng.

Nếu không còn cả điện thoại lẫn mã khôi phục, hãy nhờ quản trị viên của server đặt lại: xem [Người dùng, nhóm và quyền](users-and-groups.md).

## Tắt xác thực hai bước

Bấm hình chiếc khiên, rồi **Tắt**. Bạn cần mật khẩu và một mã từ ứng dụng hoặc một mã khôi phục. Các phiên khác của bạn sẽ bị đăng xuất.

## Xem mình đang đăng nhập ở đâu

1. Bấm hình chiếc khiên, rồi **Phiên đăng nhập của tôi**.
2. Xem danh sách: thiết bị, địa chỉ, cách đăng nhập và lần dùng cuối.
3. Bấm **Đăng xuất** cạnh mục nào bạn không nhận ra.

![Phiên đăng nhập của tôi](../images/account-security-sign-ins-vi.webp)

**Đăng xuất khỏi mọi nơi** kết thúc mọi phiên đăng nhập của tài khoản, kể cả trình duyệt đang dùng. Hãy dùng khi bị mất thiết bị.

Mỗi lần đăng nhập tự hết hạn sau 7 ngày, hoặc khi không dùng trong 3 ngày.

## Thông báo có đăng nhập mới

Khi tài khoản được dùng từ một trình duyệt hoặc nơi mới, các thiết bị khác của bạn hiện thông báo ở đầu trang.

![Thông báo có đăng nhập mới](../images/account-security-notice-vi.webp)

- Nếu là bạn, bấm **Đó là tôi**.
- Nếu không phải, bấm **Không phải tôi: đăng xuất nó**. Sau đó hãy đổi mật khẩu ngay, vì đã có người biết mật khẩu của bạn.

## Đăng nhập thiết bị khác mà không gõ mật khẩu

Tiện cho máy tính bảng, hoặc máy không phải của bạn.

1. Trên thiết bị mới, ở trang đăng nhập, chọn **Đăng nhập bằng mã QR hoặc mã**. Trang hiện một mã QR và một mã 8 chữ cái.

   ![Thiết bị mới hiện mã QR và mã](../images/account-security-code-vi.webp)

2. Trên thiết bị đã đăng nhập, bấm **Đăng nhập thiết bị khác** và nhập mã. Hoặc dùng điện thoại đã đăng nhập quét mã QR.
3. Kiểm tra đúng là thiết bị của bạn, rồi bấm **Đồng ý**. Nếu bạn không yêu cầu việc này, bấm **Từ chối**.

Mã có hiệu lực trong 5 phút.

> **Cảnh báo:** Đừng bao giờ đồng ý với mã do người khác gửi. Làm vậy là cho họ vào tài khoản của bạn.

Ứng dụng Lunaris cũng đăng nhập được qua trình duyệt: xem [Đăng nhập vào server](sign-in.md).

## Đổi mật khẩu

Chỉ quản trị viên đặt được mật khẩu, nên hãy nhờ họ. Nếu bạn là quản trị viên, đổi mật khẩu của mình ở **Quản trị**, **Người dùng**: xem [Người dùng, nhóm và quyền](users-and-groups.md).

## Nếu không được

- **Mã từ ứng dụng không được chấp nhận.** Đồng hồ điện thoại phải đúng: hãy bật ngày giờ tự động. Sau đó dùng mã mới nhất.
- **"Nhập sai mã quá nhiều lần".** Đợi vài phút rồi thử lại.
- **Bạn bị đăng xuất dù không bấm gì.** Lần đăng nhập đã quá cũ, quản trị viên đã đổi mật khẩu hoặc kết thúc phiên, hoặc phiên bị dùng từ một trình duyệt khác.
