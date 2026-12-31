# Khi gặp sự cố

Tìm hiện tượng bạn đang gặp ở dưới và thử lần lượt các bước. Nhiều khi chỉ cần cập nhật Lunaris trên cả hai máy là được: xem [Cài đặt, cập nhật, gỡ bỏ](install.md).

## Tôi không kết nối được bằng ID

Ứng dụng cho biết lỗi gì:

| Thông báo | Cần làm |
|---|---|
| **Không liên lạc được với máy kia: máy đang tắt, hoặc đang không nhận kết nối.** | Bật máy kia, mở Lunaris ở đó và bật **Cho phép điều khiển**. Kiểm tra máy có mạng và không ngủ |
| **Sai mật khẩu.** | Xem lại mật khẩu trên máy kia. Mật khẩu nằm cạnh ID và có thể đã đổi |
| **Sai mật khẩu quá nhiều lần. Hãy thử lại sau.** | Đợi ít nhất 15 phút rồi thử với mật khẩu đúng. Mỗi lần bị khoá tiếp theo sẽ lâu hơn |
| **Máy kia không trả lời.** | Thử lại. Nếu vẫn vậy, khởi động lại Lunaris trên máy kia |
| **Một trong hai máy dùng Lunaris quá cũ. Hãy cập nhật cả hai.** | Cập nhật cả hai máy |
| **Không liên lạc được với Lunadesk. Hãy kiểm tra kết nối mạng.** | Máy của bạn không có mạng, hoặc tường lửa chặn Lunaris |

Xem thêm [Kết nối bằng ID](connect-by-id.md).

## Một máy trên server bị ngoại tuyến

1. Máy đã bật và không ngủ chưa? Nếu thẻ của máy có nút **Bật máy**, hãy thử: [Quản lý máy từ xa](manage-computers.md).
2. Với Mac, và Linux có màn hình desktop: đã có ai đăng nhập vào máy chưa? Ở đó Lunaris chạy cùng phiên desktop của người dùng.
3. Mở Lunaris tại máy đó và xem **Máy này**: máy thuộc server nào, có đang kết nối không?
4. Có phải Lunaris hoặc hệ điều hành vừa được cài lại? Khi đó quản trị viên phải chọn **Đặt lại khoá của máy** cho máy này.

## Màn hình đen

- **Máy kia là Mac.** macOS phải cho phép trước. Trên máy Mac, mở **Máy này** trong Lunaris. Bấm **Mở Cài đặt hệ thống** ở từng dòng và bật Lunaris trong danh sách.

   ![Những gì macOS chưa cho phép](../images/troubleshooting-mac-vi.webp)

- **Máy kia chạy Linux.** Lần kết nối đầu tiên, máy có thể hỏi chia sẻ màn hình nào. Phải có người ở đó trả lời một lần.
- **Trong ứng dụng.** Card đồ hoạ của bạn có thể giải mã hình không tốt. Bấm dấu ba chấm trên thẻ của máy, rồi **Cài đặt stream…**, rồi **Codec, chroma, giải mã và các mục khác**. Đặt **Bộ giải mã** thành **Phần mềm**, lưu và kết nối lại.

   ![Bộ giải mã trong cài đặt stream](../images/troubleshooting-decoder-vi.webp)

- **Trong trình duyệt.** Chọn **Codec** khác trong cài đặt stream, ví dụ H.264. Hoặc thử trình duyệt khác, hay dùng ứng dụng.

## Hình chậm hoặc mờ

1. Trên trang web, bấm **⋯** của máy, rồi **Kiểm tra kết nối**. Phần này cho biết vấn đề ở đâu và nên làm gì.

   ![Kiểm tra kết nối](../images/troubleshooting-check-vi.webp)

2. Trong phiên, mở **Hình ảnh** trên thanh công cụ. Chọn **Ưu tiên mượt** khi hình bị giật, **Ưu tiên nét** khi chữ khó đọc.
3. Dùng dây mạng thay cho Wi-Fi, ở cả hai bên nếu được.
4. Nếu **Đường đi** cho thấy kết nối phải qua máy chuyển tiếp, kết nối thẳng sẽ nhanh hơn: [Truy cập từ bên ngoài](remote-access.md).

Mọi lựa chọn được giải thích trong [Cài đặt hình, tiếng và stream](stream-settings.md).

## Không có tiếng

1. Mở **Thêm** trên thanh công cụ và kiểm tra **Âm thanh** đang bật.
2. Kiểm tra âm lượng máy của bạn và của thẻ trình duyệt.
3. Trong cài đặt stream, phần **Âm thanh**, xem **Phát âm thanh** và **Âm lượng**.
4. Nếu máy kia là Mac, ở đó phải cho phép **Ghi màn hình & âm thanh hệ thống** (xem phần màn hình đen ở trên).

## Chuột hoặc bàn phím không có tác dụng

- **Bạn được mời bằng liên kết.** Có thể liên kết chỉ cho xem. Hãy xin liên kết được điều khiển: [Mời người khác bằng liên kết](invites.md).
- **Máy kia là Mac.** Cho phép **Trợ năng (Accessibility)** cho Lunaris: trên máy Mac, **Máy này**, **Mở Cài đặt hệ thống**.
- **Chỉ vài cửa sổ của máy Windows không phản ứng,** ví dụ Task Manager hoặc câu hỏi của Windows. Các cửa sổ này thuộc quyền quản trị. Hãy cài Lunaris ở đó bằng bộ cài: khi ấy Lunaris chạy như một dịch vụ và điều khiển được chúng.
- **Máy kia chạy Linux.** Trong **Cài đặt máy tính**, **Ghi hình**, xem **Bàn phím và chuột từ xa**. Nếu chưa sẵn sàng, hãy cài Lunaris ở đó bằng gói dành cho bản Linux của máy rồi khởi động lại máy.
- **Game không nhận chuột.** Xem [Bàn phím, chuột và tay cầm](keyboard-and-mouse.md).

## Không gửi được file

1. Khi kết nối bằng ID: ở máy kia, **Máy này**, bật **Gửi và nhận file**.
2. Với máy của server: quản trị viên bật **Cho phép truyền tệp** trong [cài đặt máy tính](manage-computers.md).
3. Trong cài đặt của phiên, **Truyền file** phải đang bật.
4. Nếu chỉ thiếu vài thư mục, **Quyền truy cập tệp** đang đặt là **Thư mục người dùng**.
5. Khách vào bằng liên kết không dùng được file.

Xem thêm [File và bộ nhớ tạm](files.md).

## Trang web của server không mở được

1. Máy chạy server đã bật chưa? Trong ứng dụng Lunaris ở đó, **Máy này**, **Server trên máy này** cho biết server có đang chạy không.
2. Thử mở trang ngay trên máy đó: `http://localhost:8090`. Nếu ở đó mở được mà nơi khác không được, tường lửa đang chặn hoặc địa chỉ bị sai.
3. Gõ đủ địa chỉ kèm cổng, ví dụ `http://192.168.1.10:8090`.
4. Với `https`, trình duyệt có thể cảnh báo về chứng chỉ. Điều này bình thường khi server dùng chứng chỉ tự tạo: xem [Cài đặt và cập nhật server](server-settings.md).
5. Từ ngoài mạng nhà bạn thì cần [truy cập từ xa](remote-access.md).
6. Có phải cổng đã bị đổi sang cổng không dùng được? Xem phần chi tiết kỹ thuật ở dưới.

## Tôi quên mật khẩu

**Bạn là người dùng.** Hãy nhờ quản trị viên đặt mật khẩu mới.

**Bạn là quản trị viên.** Lunaris không có lệnh đặt lại mật khẩu này. Hãy thử:

1. Nhờ một quản trị viên khác đặt mật khẩu mới: [Người dùng, nhóm và quyền](users-and-groups.md).
2. Có trình duyệt hay điện thoại nào còn đăng nhập tài khoản của bạn không? Ở đó, mở **Quản trị**, **Người dùng**, bấm hình cây bút cạnh tên bạn và đặt mật khẩu mới. Lunaris không hỏi mật khẩu cũ.
3. Khôi phục bản sao lưu từ lúc bạn còn nhớ mật khẩu: [Cài đặt và cập nhật server](server-settings.md).

**Bạn mất điện thoại có mã.** Dùng mã khôi phục: [Tài khoản và xác thực hai bước](account-security.md).

**"Đăng nhập sai quá nhiều lần".** Đợi vài phút rồi thử lại.

## Cập nhật không được

- **Ứng dụng:** mở **Máy này**, bấm **Kiểm tra cập nhật**. Nếu không được, tải lại Lunaris và cài đè lên bản cũ. Các cài đặt vẫn giữ nguyên: [Cài đặt, cập nhật, gỡ bỏ](install.md).
- **Một máy trên server:** [Quản lý máy từ xa](manage-computers.md).
- **Server:** [Cài đặt và cập nhật server](server-settings.md).

## Báo lỗi

1. Ghi lại bạn đã làm gì, thấy gì, lúc nào.
2. Ghi phiên bản Lunaris và hệ điều hành của cả hai máy.
3. Sao chép phần log vào lúc đó (xem bên dưới).
4. Xoá tên, địa chỉ, ID và mật khẩu.
5. Tạo một issue tại [github.com/collyn/lunaris/issues](https://github.com/collyn/lunaris/issues).

> **Cảnh báo:** Ai cũng đọc được những gì bạn viết ở đó. Đừng bao giờ gửi mật khẩu, mã tham gia hay liên kết mời.

## Chi tiết kỹ thuật

File log nằm ở đâu:

| Phần | Hệ điều hành | Log |
|---|---|---|
| Chia sẻ máy (agent) | Windows | `%ProgramData%\Lunaris\agent-service.log` |
| Chia sẻ máy (agent) | Mac | `~/Library/Logs/Lunaris/agent.log` |
| Chia sẻ máy (agent) | Linux | `journalctl --user -u lunaris-agent` |
| Ứng dụng | Windows | `%LOCALAPPDATA%\Lunaris\client.log` |
| Server | Windows | `%ProgramData%\Lunaris\Server\server.log` |
| Server | Mac | `/Library/Logs/lunaris-server.log` |
| Server | Linux | `journalctl -u lunaris-server` |
| Server | Docker | `docker logs lunaris-server` |

Trên server Linux, các lệnh sau cho xem tình trạng và đưa cổng về mặc định:

```
lunaris-server status
sudo lunaris-server reset-ports
sudo systemctl restart lunaris-server
```

Cổng mặc định là 8090 (http) và 8443 (https). Xem thêm [Dòng lệnh](command-line.md) và [docs/server.md](https://github.com/collyn/lunaris/blob/main/docs/server.md).
