# Mời người khác bằng liên kết

Cho một người không có tài khoản xem hoặc điều khiển một máy trong thời gian ngắn. Họ chỉ cần liên kết và một trình duyệt. Chỉ quản trị viên tạo được liên kết, trên trang web của server.

## Tạo liên kết

1. Trong danh sách máy, bấm nút **⋯** của máy (1), rồi **Mời người khác (gửi link)** (2).

   ![Menu của máy: 1 nút mở menu, 2 mời người khác](../images/invites-menu-vi.webp)

2. Chọn cách liên kết hoạt động (xem bảng dưới) và bấm **Tạo link**.

   ![Các lựa chọn của liên kết](../images/invites-dialog-vi.webp)

3. Bấm **Sao chép** (1) và gửi liên kết cho người đó.

   ![Liên kết mới: 1 sao chép, 2 thu hồi](../images/invites-link-vi.webp)

> **Cảnh báo:** Ai có liên kết cũng dùng được. Chỉ gửi cho đúng người bạn mời. Liên kết chỉ hiện một lần: nếu làm mất, hãy tạo cái khác.

| Lựa chọn | Tác dụng |
|---|---|
| **Cho ai (không bắt buộc)** (1) | Ghi chú cho bạn, để sau này nhận ra liên kết |
| **Hiệu lực trong** (2) | 15 phút, 1 giờ, 8 giờ hoặc 24 giờ. Hết giờ thì khách bị ngắt |
| **Số người được vào** (3) | Bao nhiêu người được mở liên kết, từ 1 đến 20 |
| **Cho phép điều khiển (chuột và bàn phím); nếu không thì chỉ được xem** (4) | Tắt: khách chỉ xem. Bật khi họ cần thao tác trên máy |
| **Người ở máy phải chấp nhận trước** (5) | Bật: phải có người ngồi ở máy đồng ý. Chỉ tắt khi không có ai ở đó và bạn tin khách |

## Khách làm gì

1. Họ mở liên kết bằng trình duyệt trên máy tính, điện thoại hoặc máy tính bảng. Không phải cài gì.
2. Họ nhập tên và bấm **Tham gia**.

   ![Khách nhập tên](../images/invites-guest-name-vi.webp)

3. Họ chờ người ở máy chấp nhận, nếu bạn để bật mục đó.
4. Họ thấy màn hình máy. Nếu được điều khiển, họ dùng được chuột, bàn phím và trò chuyện.

   ![Những gì khách thấy](../images/invites-guest-vi.webp)

Khách không gửi hay lấy được file và không khởi động lại được máy. Họ không thấy máy nào khác của bạn.

## Người ở máy thấy gì

Một câu hỏi hiện ra với tên mà khách đã nhập. Câu hỏi cho biết khách được điều khiển hay chỉ xem, và ai đã tạo liên kết. Họ bấm **Chấp nhận** hoặc **Từ chối**. Nếu không trả lời trong 30 giây, khách bị từ chối.

![Câu hỏi hiện ở máy](../images/invites-question-vi.webp)

## Kết thúc

Liên kết tự hết hiệu lực khi hết giờ. Muốn dừng sớm hơn:

1. Mở lại **Mời người khác (gửi link)** của máy đó.
2. Ở phần **Link đang hiệu lực**, bấm **Thu hồi**.

Phiên của khách kết thúc ngay và liên kết không dùng được nữa. Khách sẽ thấy dòng **Phiên đã kết thúc**.

Việc tạo, mở và thu hồi liên kết được ghi trong [nhật ký truy cập](sessions-and-log.md).

## Nếu không được

- **Menu không có Mời người khác (gửi link).** Bạn không phải quản trị viên, Lunaris trên máy đó quá cũ, hoặc máy được thêm bằng địa chỉ. Liên kết chỉ dùng cho máy đã tham gia server.
- **Khách không mở được trang.** Liên kết dẫn tới địa chỉ server của bạn. Từ ngoài mạng nhà bạn thì server phải truy cập được: xem [Truy cập từ bên ngoài](remote-access.md).
- **Khách luôn bị từ chối.** Không có ai trả lời ở máy. Phải có người đăng nhập ở đó và Lunaris đang chạy. Hoặc tạo liên kết không cần hỏi.
- **Bạn muốn giúp một người không có server.** Hãy dùng ID: [Kết nối bằng ID](connect-by-id.md).
