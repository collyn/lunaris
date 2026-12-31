# RustDesk, Sunshine, RDP và VNC

Lunaris cũng kết nối được tới máy không cài Lunaris, nếu máy đó chạy RustDesk, Sunshine, Remote Desktop (RDP), VNC hoặc tính năng chia sẻ màn hình của Mac. Các máy này nằm chung danh sách với những máy khác.

![Ba máy thuộc loại khác trên trang web](../images/other-computers-cards-vi.webp)

## Cần chuẩn bị gì

- Một server Lunaris và tài khoản quản trị trên đó. Khi máy đã được thêm, ai được dùng máy Lunaris làm cầu nối thì cũng kết nối được tới máy này.
- Một máy có Lunaris đang bật, cùng mạng với máy bạn muốn thêm. Kết nối sẽ đi qua máy này.

Không có máy nào như vậy? Server có thể tự làm việc này: xem **Cổng kết nối của máy chủ** trong [Cài đặt và cập nhật server](server-settings.md).

Trên máy kia, hãy chuẩn bị:

| Loại | Cần có sẵn trên máy đó |
|---|---|
| **RustDesk** | RustDesk đang chạy, đã bật truy cập trực tiếp bằng địa chỉ IP trong cài đặt của nó, và có mật khẩu cố định. Không kết nối được bằng ID của RustDesk. |
| **Sunshine** | Sunshine đã cài và đang chạy, và bạn mở được trang web của nó để nhập mã PIN. |
| **RDP** | Đã bật Remote Desktop (Windows: Cài đặt, Hệ thống, Remote Desktop). |
| **VNC** | Một VNC server đang chạy, có hoặc không có mật khẩu VNC. |
| **Apple Remote** | Máy Mac đã bật chia sẻ màn hình (Cài đặt hệ thống, Cài đặt chung, Chia sẻ). |

> **Cảnh báo:** RustDesk bằng địa chỉ IP và VNC gửi hình cùng những gì bạn gõ mà không mã hoá, trên đoạn giữa máy đó và máy Lunaris làm cầu nối. Với **Apple Remote**, chỉ phần đăng nhập được mã hoá. Hãy dùng trong mạng mà bạn tin tưởng, hoặc qua VPN.

## Thêm máy

1. Trong ứng dụng, bấm dấu cộng phía trên danh sách máy. Trên trang web, bấm **Thêm máy**. Nếu trang web đang ở chế độ **Đơn giản**, bấm tiếp dòng bắt đầu bằng **Cách khác: RustDesk, Sunshine**.
2. Chọn loại máy (1).
3. Nhập **Tên** (2). Ở **Qua máy Lunaris nào** (3), chọn một máy cùng mạng.
4. Nhập địa chỉ (4) và các ô còn lại. Cổng đã được điền sẵn: chỉ đổi khi máy đó dùng cổng khác.
5. Bấm **Thêm** (5).

![Mẫu thêm máy Remote Desktop trong ứng dụng](../images/other-computers-form-vi.webp)

Mẫu trên trang web có các ô giống như vậy:

![Mẫu thêm máy RustDesk trên trang web](../images/other-computers-web-vi.webp)

### RustDesk

Nhập **Địa chỉ IP** và **Mật khẩu** của RustDesk trên máy đó.

### Sunshine: nhập mã PIN

Sau khi bấm **Thêm**, một mã PIN hiện ra. Hãy mở trang web của Sunshine trên máy kia, chọn mục PIN rồi nhập mã. Bạn có 5 phút. Nếu Sunshine hỏi tên thì đặt tên nào cũng được. Sau đó Lunaris tự hoàn tất.

![Mã PIN cần nhập vào Sunshine](../images/other-computers-pin-vi.webp)

| Ô | Tác dụng | Khi nào nên đổi |
|---|---|---|
| **Ứng dụng** | Sunshine sẽ mở gì. **Desktop** là cả màn hình. | Muốn mở thẳng một trò chơi: nhập đúng tên của nó trong Sunshine. |
| **Độ phân giải** | Kích thước hình lớn nhất. | Khi màn hình lớn hơn 1920x1080. |
| **Bitrate (Mbit/s)** | Lượng dữ liệu nhiều nhất dành cho hình. | Tăng lên để hình nét hơn khi mạng nhanh. |
| **Con trỏ** | **Trong hình (con trỏ của máy kia)** hiện đúng con trỏ của máy đó. **Vẽ tại đây (không trễ; chỉ có mũi tên)** đi theo tay bạn ngay, nhưng luôn là mũi tên. | Khi thấy con trỏ bị chậm. |

### RDP

| Ô | Tác dụng | Khi nào nên đổi |
|---|---|---|
| **Tên người dùng**, **Mật khẩu** | Tài khoản Windows dùng để đăng nhập. | |
| **Miền** | Miền (domain) của mạng công ty. | Chỉ khi tài khoản của bạn thuộc một miền. |
| **Bảo mật** | Cách đăng nhập. **NLA (khuyên dùng)** đăng nhập trước khi mở màn hình. **TLS (đăng nhập trên màn hình máy đó)** hiện màn hình đăng nhập. **Cách nào cũng được** dùng cách mà máy đó hỗ trợ. | Khi máy đó từ chối NLA. |
| **Độ phân giải** | **auto** vừa với cửa sổ của bạn. Bạn có thể nhập kích thước cố định, ví dụ 1920x1080. | Khi một chương trình cần kích thước cố định. |

Khi bạn bấm **Thêm**, Lunaris ghi nhớ chứng chỉ của máy đó. Nếu sau này chứng chỉ thay đổi, Lunaris sẽ từ chối kết nối. Nhờ vậy, máy khác không thể giả làm máy của bạn.

> **Lưu ý:** Trên trang web, một số chữ trong mẫu này vẫn là tiếng Anh, ví dụ **User name** (tên người dùng) và **Domain** (miền).

### VNC và Mac

Với VNC, nhập mật khẩu VNC nếu có. Với **Apple Remote**, nhập tên (**Mac account**) và mật khẩu của một tài khoản trên máy Mac được phép dùng chia sẻ màn hình.

**Chế độ** là **Điều khiển**, hoặc **Chỉ xem** nếu không muốn ai dùng chuột và bàn phím ở máy đó.

## Kết nối

Bấm **Kết nối** trên thẻ như với mọi máy khác. Những gì dùng được:

| | Hình, chuột, bàn phím | Âm thanh | Sao chép và dán văn bản | File |
|---|---|---|---|---|
| **RustDesk** | Có | Có | Có | Có |
| **Sunshine** | Có | Có | Không | Không |
| **RDP** | Có | Không | Có | Không |
| **VNC** | Có | Không | Có, không giữ được dấu tiếng Việt | Không |
| **Apple Remote** | Có | Không | Có, không giữ được dấu tiếng Việt | Không |

Các loại máy này không hỗ trợ: đánh thức máy, khởi động lại từ Lunaris, trò chuyện và [mở riêng một ứng dụng](application-windows.md). Muốn có những tính năng đó, hãy cài Lunaris lên máy: xem [Thêm máy tính](add-computers.md).

> **Lưu ý:** Mỗi lúc, một máy Lunaris chỉ làm cầu nối cho một máy như vậy. Phiên mới đi qua nó, hoặc một phiên khác trên chính nó, sẽ kết thúc phiên đang mở.

## Sửa hoặc xoá một máy

- **Trong ứng dụng:** mở menu ba chấm trên thẻ, chọn **Sửa máy…** hoặc **Xoá khỏi danh sách…**.
- **Trên trang web:** mở menu của thẻ, chọn **Sửa** hoặc **Xoá**.

Mật khẩu đã lưu không hiện ra. Để trống ô đó nếu muốn giữ nguyên. Khi máy Lunaris làm cầu nối đang ngoại tuyến, bạn chỉ đổi được tên.

## Một máy, nhiều cách kết nối

Ví dụ, một máy có thể vừa có Lunaris vừa có RDP. Trên trang web, bạn có thể gộp cả hai vào một thẻ:

- Chọn **Thêm cách kết nối** trong danh sách bên cạnh **Kết nối**.
- Hoặc sửa máy đó rồi chọn thẻ kia ở **Cùng một máy với**.

Khi đó, mũi tên bên cạnh **Kết nối** liệt kê mọi cách.

## Nếu không được

- **Không thấy các loại máy trong mẫu.** Không có máy Lunaris nào đang trực tuyến để đi qua. Hãy bật một máy, hoặc bật cổng kết nối của máy chủ.
- **Không kết nối tới được.** Hãy kiểm tra máy đó có bật không, địa chỉ có đúng không, và nó có cùng mạng với máy Lunaris làm cầu nối không. Tường lửa trên máy đó có thể đang chặn cổng.
- **RustDesk không trả lời.** Hãy bật truy cập trực tiếp bằng IP trong cài đặt bảo mật của RustDesk trên máy đó.
- **Mã PIN hết hạn.** Bấm **Quay lại** rồi bấm **Thêm** lần nữa để lấy mã mới.
- **RDP từ chối sau khi cài lại Windows.** Chứng chỉ của máy đã đổi. Nếu bạn biết rõ lý do, hãy xoá máy khỏi danh sách rồi thêm lại.
- **Máy Mac không nhận loại VNC.** Với máy Mac, hãy chọn **Apple Remote**.

## Các cổng

| Loại | Cổng mặc định |
|---|---|
| RustDesk | 21118 |
| Sunshine | 47989 (Sunshine còn dùng thêm các cổng lân cận) |
| RDP | 3389 |
| VNC, Apple Remote | 5900 |

Chỉ máy Lunaris làm cầu nối cần tới được các cổng này. Không cần mở chúng ra internet. Xem thêm về cổng kết nối trong [tài liệu server](https://github.com/collyn/lunaris/blob/main/docs/server.md).
