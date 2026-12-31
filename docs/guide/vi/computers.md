# Danh sách máy tính

Mọi phiên điều khiển đều bắt đầu từ danh sách máy tính. Trong ứng dụng, danh sách nằm ở trang **Kết nối**. Trên trang web của server, bạn thấy danh sách ngay sau khi đăng nhập.

## Kết nối tới một máy

1. Mở ứng dụng. Các máy nằm dưới mục **Máy tính**. Máy trên server của bạn hoặc của công ty sẽ hiện ra sau khi bạn [đăng nhập](sign-in.md).
2. Tìm máy cần dùng. Chấm xanh và chữ **Trực tuyến** cho biết máy đang kết nối được.
3. Bấm **Kết nối**, hoặc bấm đúp vào thẻ của máy.

![Danh sách máy tính trong ứng dụng](../images/computers-app-list-vi.webp)

1. Tìm theo tên, địa chỉ hoặc ID.
2. Tất cả máy tính, máy yêu thích, hoặc máy vừa dùng gần đây.
3. **Lọc và sắp xếp**.
4. Xem dạng thẻ (**Lưới**) hoặc dạng dòng (**Danh sách**).
5. **Thêm máy** (chỉ quản trị viên). Xem [Thêm máy tính](add-computers.md).
6. **Làm mới**. Khi bạn đang xem, danh sách cũng tự làm mới mỗi 10 giây.
7. **Đăng xuất** khỏi server.

Những máy bạn từng vào [bằng ID](connect-by-id.md) cũng nằm trong danh sách này mà không cần đăng nhập. Ứng dụng không biết trước các máy đó có đang bật hay không, nên không hiện **Trực tuyến** hay **Ngoại tuyến**.

## Trên thẻ của máy có gì

![Thẻ của hai máy, trong đó một máy đang tắt](../images/computers-app-card-vi.webp)

1. Hình màn hình bạn thấy lần gần nhất. Để con trỏ lên hình để xem lớn hơn. Máy chưa mở lần nào thì hiện biểu tượng hệ điều hành.
2. Ngôi sao: đưa máy vào yêu thích.
3. **Thêm**: mọi việc khác bạn làm được với máy này.
4. **Kết nối**. Khi máy đang mở, nút này đổi thành **Hiện cửa sổ** và đưa cửa sổ hoặc tab của máy lên trước.
5. **Cách kết nối khác**.
6. **File**: gửi và nhận file mà không cần mở màn hình. Xem [File và bộ nhớ tạm](files.md).
7. **Bật máy**: bật một máy đang tắt.

Hình màn hình chỉ có trong ứng dụng. Hình được lưu trên máy của bạn và có thể tắt trong [Cài đặt của ứng dụng](app-settings.md). Khi bạn đăng xuất, hình của các máy trên server bị xoá.

## Tìm một máy

- **Tìm kiếm:** gõ một phần tên, địa chỉ hoặc ID, có dấu hay không dấu đều được. Khi chỉ còn một máy, nhấn Enter để mở máy đó. Trong ứng dụng, bạn có thể gõ ngay khi đang ở danh sách.
- **Yêu thích:** bấm ngôi sao của máy, rồi bấm **Yêu thích**. Thứ tự thông thường cũng đưa máy yêu thích lên đầu.
- **Gần đây:** các máy bạn đã kết nối, máy dùng sau cùng nằm trước.
- **Loại máy:** khi danh sách có nhiều loại (Lunaris, qua ID, RustDesk, Sunshine, RDP, VNC), sẽ có một hàng nút để xem riêng từng loại.
- **Trạng thái và thứ tự:** trong ứng dụng, bấm **Lọc và sắp xếp**. Trên trang web, dùng hai ô chọn cạnh ô tìm kiếm.

![Danh sách dạng dòng, đang mở menu lọc](../images/computers-app-lines-vi.webp)

| Lựa chọn | Tác dụng |
|---|---|
| **Tất cả trạng thái**, **Chỉ máy trực tuyến**, **Chỉ máy ngoại tuyến** | Chọn những máy được hiện |
| **Yêu thích trước** | Thứ tự thông thường |
| **Tên** (trang web: **Theo tên**) | Theo tên |
| **Trạng thái** (trang web: **Theo trạng thái**) | Máy đang bật nằm trước |
| **Lần kết nối gần nhất** | Máy dùng sau cùng nằm trước |

> **Lưu ý:** danh sách yêu thích và gần đây được lưu trên thiết bị bạn đang dùng, riêng cho từng tài khoản. Ứng dụng và mỗi trình duyệt có danh sách riêng.

## Cách kết nối khác

Bấm mũi tên cạnh nút **Kết nối**.

![Menu của mũi tên cạnh nút Kết nối](../images/computers-app-ways-vi.webp)

| Trong ứng dụng | Tác dụng |
|---|---|
| **Mở trên trình duyệt** | Mở máy trên trang web. Có thể bạn phải đăng nhập ở đó |
| **Mở một ứng dụng…** | Mở một chương trình của máy kia trong cửa sổ riêng. Xem [Mở riêng một ứng dụng](application-windows.md) |
| **Kết nối bằng ID** | Đi qua Lunadesk và dùng mật khẩu của máy. Chỉ hiện khi bạn từng vào máy này bằng ID |

Trên trang web, mũi tên có **Mở bằng ứng dụng Lunaris**, **Mở một ứng dụng…** và từng cách kết nối nếu máy có nhiều cách. Để chọn mở bằng tab hay cửa sổ trong ứng dụng, xem [Tab và cửa sổ](tabs-and-windows.md).

## Menu của máy

Trong ứng dụng, bấm nút ba chấm trên thẻ.

![Menu của máy mà quản trị viên nhìn thấy](../images/computers-app-menu-vi.webp)

| Mục | Tác dụng | Ai thấy |
|---|---|---|
| **Gửi và nhận file** | Mở file của cả hai máy | Mọi người |
| **Cài đặt stream…** | Hình và tiếng riêng cho máy này. Xem [Cài đặt hình, tiếng và stream](stream-settings.md) | Mọi người |
| **Cài đặt máy tính…** | Cài đặt được lưu trên chính máy đó | Quản trị viên |
| **Đổi tên…** | Đặt tên khác trong danh sách | Quản trị viên |
| **Sửa địa chỉ và mật khẩu…** | Dành cho máy được thêm bằng địa chỉ | Quản trị viên |
| **Agent và cập nhật…** hoặc **Cập nhật agent…** | Phiên bản Lunaris trên máy đó và việc cập nhật | Quản trị viên |
| **Cài chuột game…** | Dành cho game không nhận chuột từ xa thông thường. Chỉ có trên Windows | Quản trị viên |
| **Khởi động lại…** | Khởi động lại máy. Xem [Quản lý máy từ xa](manage-computers.md) | Quản trị viên |
| **Đặt lại khoá…** | Dùng khi máy đã cài lại và bị server từ chối | Quản trị viên |
| **Xoá khỏi server…** | Bỏ máy khỏi danh sách | Quản trị viên |

Menu chỉ hiện những mục phù hợp với máy. Máy kết nối bằng ID có **Mở trên trình duyệt**, **Cài đặt stream…**, **Đặt tên…** và **Xoá khỏi danh sách**.

Menu trên trang web còn có **Kiểm tra kết nối** và, với quản trị viên, **Mời người khác (gửi link)**. Xem [Mời người khác bằng liên kết](invites.md).

## Bật một máy đang tắt

1. Bấm **Bật máy** trên thẻ của máy.
2. Chờ máy chuyển sang **Trực tuyến**. Việc này có thể mất khoảng một phút.
3. Bấm **Kết nối**.

Nút này hiện khi server đã biết card mạng của máy. Server biết được điều đó khi máy kết nối tới. Máy cũng phải bật sẵn Wake-on-LAN, cả trong BIOS lẫn trong cài đặt card mạng. Máy dùng Wi-Fi thường không bật được theo cách này.

## Đổi tên máy

Chỉ quản trị viên đổi được tên máy trên server. Mọi người dùng server đều thấy tên mới.

1. Chọn **Đổi tên…** trong menu của máy. Trên trang web, chọn **Đổi tên** hoặc bấm hình cây bút cạnh tên máy.
2. Gõ tên rồi bấm **Lưu**. Để trống nếu muốn dùng lại tên của chính máy đó.

Với máy kết nối bằng ID, chọn **Đặt tên…**. Chỉ mình bạn thấy tên này.

## Danh sách trên trang web

![Danh sách máy tính trên trang web](../images/computers-web-list-vi.webp)

1. Tìm kiếm.
2. Loại máy.
3. Tất cả, yêu thích hoặc gần đây.
4. Máy trực tuyến, ngoại tuyến hoặc cả hai.
5. Thứ tự.
6. Dạng thẻ hoặc dạng dòng.
7. **Đơn giản** hoặc **Nâng cao**.

### Một thẻ, nhiều cách kết nối

Có máy kết nối được bằng nhiều cách, ví dụ bằng cả Lunaris và RustDesk. Trang web gộp máy đó vào một thẻ, mỗi cách là một nút. Bấm cách bạn muốn rồi bấm **Kết nối**. Trang web sẽ nhớ lựa chọn này.

![Một máy có ba cách kết nối](../images/computers-web-ways-vi.webp)

Trong ứng dụng, mỗi cách hiện thành một máy riêng. Quản trị viên chọn trên trang web những mục nào là cùng một máy. Xem [RustDesk, Sunshine, RDP và VNC](other-computers.md).

### Đơn giản và Nâng cao

Nút chuyển ở đầu trang quyết định trang hiện nhiều hay ít. **Đơn giản** chỉ để lại nút **Kết nối** trên thẻ, mọi thứ khác nằm trong menu ba chấm. **Nâng cao** hiện cả địa chỉ, các cách kết nối, mũi tên và nút **File** trên thẻ.

![Thẻ của máy và menu ở chế độ Đơn giản](../images/computers-web-simple-vi.webp)

Lúc đầu, quản trị viên thấy **Nâng cao**, người khác thấy **Đơn giản**. Lựa chọn của bạn được lưu trong trình duyệt này.

## Nếu không được

| Bạn thấy | Cách xử lý |
|---|---|
| Đăng nhập rồi mà danh sách trống | Nhờ quản trị viên cấp quyền dùng máy cho bạn. Xem [Người dùng, nhóm và quyền](users-and-groups.md) |
| **Không có máy nào khớp** | Xoá ô tìm kiếm, xem lại loại máy và mục **Chỉ máy trực tuyến** hoặc **Chỉ máy ngoại tuyến** |
| Máy luôn **Ngoại tuyến** | Máy đang tắt, đang ngủ, mất mạng, hoặc Lunaris không chạy trên máy đó |
| Máy đang tắt nhưng không có nút **Bật máy** | Server chưa biết card mạng của máy. Hãy bật máy một lần để máy kết nối tới server |
