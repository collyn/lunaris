# Quản lý máy từ xa

Đổi cài đặt của một máy trên server, cập nhật Lunaris, khởi động lại hoặc bật máy mà không cần đến tận nơi. Mọi việc ở đây dành cho quản trị viên, trừ việc bật máy: ai được dùng máy thì cũng bật được máy.

## Đổi cài đặt của một máy

Máy đó phải đang bật và trực tuyến.

1. Trong ứng dụng Lunaris, bấm dấu ba chấm trên thẻ của máy (1), rồi **Cài đặt máy tính…** (2). Trên trang web, bấm **⋯**, rồi **Cài đặt máy tính**.

   ![Menu của máy trong ứng dụng: 1 mở menu, 2 cài đặt, 3 agent và cập nhật, 4 khởi động lại, 5 xoá](../images/manage-computers-menu-vi.webp)

2. Chọn một phần ở trên cùng và thay đổi.
3. Bấm **Lưu**.

![Cài đặt máy tính trong ứng dụng](../images/manage-computers-settings-vi.webp)

> **Lưu ý:** Khi lưu, máy đó khởi động lại phần chia sẻ nên các phiên trên máy kết thúc. Một lát sau có thể kết nối lại.

Trên trang web, các cài đặt này trông như sau. Ở đó còn có phần **Ứng dụng**: xem [Mở riêng một ứng dụng](application-windows.md).

![Cài đặt máy tính trên trang web](../images/manage-computers-web-settings-vi.webp)

### Bảo mật

| Cài đặt | Tác dụng |
|---|---|
| **Mật khẩu** | Mật khẩu truy cập cho kết nối trực tiếp và RustDesk. Bấm **Hiện** để xem (trong ứng dụng: hình con mắt). Đây không phải mật khẩu đi kèm ID |
| **Mật khẩu ngẫu nhiên mới** (trong ứng dụng: **Tạo mật khẩu ngẫu nhiên**) | **Tạo** sẽ tạo mật khẩu mới. Ai đang dùng mật khẩu cũ đều cần mật khẩu mới |
| **Đặt mật khẩu** | Mật khẩu do bạn chọn, từ 12 đến 128 ký tự |
| **Kết nối trực tiếp** | Người kết nối thẳng tới máy vào bằng cách nào: bằng mật khẩu, bằng sự đồng ý ở máy, hoặc một trong hai |
| **Phiên qua máy chủ này** | **Tin cậy**: người có quyền vào được ngay. **Hỏi trên máy tính**: lần nào cũng phải có người ở máy chấp nhận |
| **Hỏi khi có người lạ vào** | Hỏi ở máy khi có người kết nối bằng ID lần đầu |
| **Cho phép bảng nhớ tạm** | Sao chép ở máy này, dán ở máy kia |
| **Cho phép truyền tệp** | Gửi và nhận file |
| **Quyền truy cập tệp** | **Thư mục người dùng**: chỉ file của người dùng đó. **Toàn bộ ổ đĩa**: tất cả |

> **Cảnh báo:** Đừng chọn **Hỏi trên máy tính** cho máy không có ai ngồi. Sẽ không ai cho bạn vào được.

### Mạng, Ghi hình

- **Mạng**: bật hoặc tắt kết nối trực tiếp và kết nối từ RustDesk. Xem [RustDesk, Sunshine, RDP và VNC](other-computers.md).
- **Ghi hình**: cách máy Linux dùng Wayland ghi màn hình, và **Bàn phím và chuột từ xa** ở đó đã sẵn sàng chưa.

### Màn che

Người điều khiển có thể che màn hình của máy Windows (Windows 10 bản 2004 trở lên) để người ở đó không thấy việc đang làm. Ở đây bạn chọn **Dòng chữ** hiện lên thay thế. **Hình ảnh** chỉ chọn được trên trang web. Lưu phần này không làm ngắt phiên.

![Màn che trên trang web](../images/manage-computers-web-cover-vi.webp)

## Đổi tên máy

Trong ứng dụng: dấu ba chấm, **Đổi tên…**. Trên trang web: menu **⋯**, hoặc hình cây bút cạnh tên khi bật **Nâng cao**. Máy không cần trực tuyến.

## Cập nhật Lunaris trên một máy

Phần của Lunaris dùng để chia sẻ máy được gọi là *agent*. Server có thể bảo agent tự cập nhật.

1. Trong ứng dụng: dấu ba chấm, rồi **Agent và cập nhật…** hoặc **Cập nhật agent…**. Trên trang web: **⋯**, rồi **Agent và cập nhật**.
2. So phiên bản trên máy với phiên bản của server.
3. Bấm **Cập nhật ngay**.

![Có bản cập nhật, trên trang web](../images/manage-computers-web-update-vi.webp)

Việc này mất khoảng một phút. Các phiên trên máy đó kết thúc, rồi máy tự kết nối lại.

Nếu không có **Cập nhật ngay**, cửa sổ sẽ chỉ cách cập nhật tại máy đó, thường là một lệnh để sao chép. Server được cập nhật riêng, và nên làm trước: xem [Cài đặt và cập nhật server](server-settings.md).

## Khởi động lại một máy

Trong ứng dụng:

1. Bấm dấu ba chấm trên thẻ, rồi **Khởi động lại…**.
2. Chọn **Máy tính**, hoặc **Chỉ agent** khi chỉ có Lunaris bị treo.
3. Bấm **Khởi động lại**. Nếu có người khác đang kết nối, bạn sẽ được báo trước.

![Khởi động lại trong ứng dụng](../images/manage-computers-restart-vi.webp)

Trên trang web, bạn làm việc này trong phiên: mở **Thêm** trên thanh công cụ, rồi **Khởi động lại máy** hoặc **Chỉ khởi động lại agent**. Trang tự kết nối lại khi máy chạy lại.

> **Cảnh báo:** Các chương trình trên máy bị đóng và những gì chưa lưu ở đó sẽ mất.

## Bật một máy đang tắt

Bấm **Bật máy** trên thẻ của máy đang ngoại tuyến, trong ứng dụng hoặc trên trang web.

![Bật máy trên trang web](../images/manage-computers-web-wake-vi.webp)

Có thể mất một phút máy mới trực tuyến. Điều kiện:

- Máy đã từng trực tuyến trên server này ít nhất một lần, để server biết card mạng của nó.
- *Wake-on-LAN* đã bật trong firmware (BIOS) của máy và cho card mạng.
- Máy cắm dây mạng. Qua Wi-Fi hiếm khi được.
- Server, hoặc một máy khác của server đang bật, nằm trong cùng mạng nội bộ.

## Khi máy bị từ chối sau khi cài lại Lunaris

Server nhận ra mỗi máy bằng một khoá. Sau khi cài mới, khoá thay đổi và server từ chối máy đó. Chọn **Đặt lại khoá…** trong ứng dụng, hoặc **Đặt lại khoá của máy** trên trang web. Sau đó máy đăng nhập lại được. Chỉ làm khi bạn biết vì sao khoá thay đổi.

## Xoá một máy

1. Trong ứng dụng: dấu ba chấm, **Xoá khỏi server…**. Trên trang web: **⋯**, **Xoá**.
2. Xác nhận.

Các phiên trên máy dừng lại và máy không đăng nhập vào server được nữa. Lunaris vẫn còn trên máy đó. Muốn gỡ luôn, xem [Cài đặt, cập nhật, gỡ bỏ](install.md).

## Nếu không được

- **Không đọc được cài đặt.** Máy đang tắt hoặc ngoại tuyến. Hãy bật máy, hoặc xem [Khi gặp sự cố](troubleshooting.md).
- **Đọc được nhưng không đổi được cài đặt.** Agent ở đó cũ hơn bản 0.9.6. Hãy cập nhật.
- **Không thấy mật khẩu và kết nối trực tiếp.** Máy được thêm bằng địa chỉ: hãy đổi các mục này ngay tại máy đó.
- **Không có nút Bật máy.** Server chưa biết card mạng của máy. Hãy bật máy bằng tay một lần và để nó kết nối.
- **Máy từ chối khởi động lại hoặc cập nhật.** Việc này đã bị tắt tại máy đó.

## Chi tiết kỹ thuật

Người ở máy có thể cấm server khởi động lại và cập nhật máy:

```
lunaris-agent set server-restart deny
lunaris-agent set server-update deny
```

Bản cập nhật chỉ được cài khi chữ ký của nó đúng. Xem thêm [Dòng lệnh](command-line.md) và [docs/agent.md](https://github.com/collyn/lunaris/blob/main/docs/agent.md).
