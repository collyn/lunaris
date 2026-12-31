# Máy này: ai được kết nối

Trang **Máy này** trong ứng dụng nói về chính máy bạn đang ngồi: ai đang kết nối, ai được kết nối, server của máy và việc cập nhật.

## Công tắc nhanh

Khung bên trái có những thứ quan trọng nhất: công tắc **Cho phép điều khiển**, ID và mật khẩu. Các nút ở đó được giải thích trong [Kết nối bằng ID](connect-by-id.md#cho-phép-điều-khiển-một-máy). Khi cửa sổ nhỏ, khung này nằm ở trang **Kết nối**.

Nếu máy thuộc một server, khung này cũng cho biết người dùng của server kết nối được. Bấm **Cho vào bằng ID nữa** để bật thêm ID.

![Khung bên trái của một máy thuộc server](../images/this-computer-panel-server-vi.webp)

## Các phần của trang

![Trang Máy này](../images/this-computer-page-vi.webp)

1. **Đang kết nối**: ai đang ở trong máy lúc này.
2. **Điều khiển bằng ID**: ai được kết nối bằng ID và được làm gì.
3. **Máy chủ Lunaris**: server mà máy này thuộc về.
4. **Server trên máy này**: server chạy ngay trên máy này.
5. **Lunaris**: phiên bản, cập nhật, khởi động.

> **Lưu ý:** Trên Windows, máy hỏi quyền quản trị khi bạn thay đổi mục ở đây.

## Đang kết nối

![Hai người đang kết nối](../images/this-computer-people-vi.webp)

Tất cả những người đang kết nối, bằng ID hoặc qua server, và đã bao lâu. **Ngắt** kết thúc phiên của người đó. Họ vẫn kết nối lại được; muốn họ không vào nữa, hãy tạo mật khẩu mới hoặc [chặn họ](connect-by-id.md#khi-có-người-lạ-vào).

## Điều khiển bằng ID

![Các công tắc của Điều khiển bằng ID](../images/this-computer-by-id-vi.webp)

| | Mục | Tác dụng | Khi nào nên đổi |
|---|---|---|---|
| 1 | Công tắc trên cùng | Cho hoặc không cho vào bằng ID. Không ảnh hưởng tới người vào qua server. | Tắt khi không cần. |
| 2 | **Mật khẩu**: **Tự đặt…**, **Mật khẩu mới** | Mật khẩu do bạn chọn, hoặc mật khẩu mới do Lunaris tạo. Mật khẩu cũ hết tác dụng. | Khi người không nên biết đã biết mật khẩu. |
| 3 | **Bất kỳ ai có mật khẩu** | Bật: chỉ cần mật khẩu. Tắt: chỉ những tài khoản Lunadesk bạn đã cho phép, và vẫn cần mật khẩu. | Tắt để an toàn hơn, nếu bạn kết nối từ trình duyệt bằng tài khoản. |
| 4 | **Văn bản clipboard** | Chữ sao chép ở máy này dán được ở máy kia. | Tắt nếu bạn hay sao chép thứ bí mật. Áp dụng từ phiên sau. |
| 5 | **Gửi và nhận file** | Người kia gửi được file vào đây và lấy được file từ đây. | Tắt nếu họ chỉ cần xem và bấm chuột. |
| 6 | **Hỏi khi có người lạ vào** | Hiện câu **Bạn có quen người này không?** trên máy này khi ai đó kết nối lần đầu. | Tắt nếu không có ai ngồi ở máy này. Áp dụng từ phiên sau. |
| 7 | **Tài khoản Lunadesk** | **Cho phép tài khoản** để thêm, **Xoá** để bỏ: [cách làm](connect-by-id.md#ai-được-kết-nối). | Khi đã tắt **Bất kỳ ai có mật khẩu**. |
| 8 | **Đã chặn** | Những người bạn đã chặn. **Bỏ chặn** để họ kết nối lại được. Chỉ hiện khi có người bị chặn. | |

## Máy chủ Lunaris

Server riêng giữ danh sách nhiều máy và tài khoản của những người được dùng. Kết nối bằng ID thì không cần server.

### Thêm máy này vào server

1. Bấm **Thêm vào máy chủ**.
2. Nhập địa chỉ server, tên đăng nhập và mật khẩu của một quản trị viên. Nếu tài khoản có xác thực hai bước, ứng dụng hỏi thêm mã.
3. Bấm **Kết nối**.

![Thêm máy này vào server](../images/this-computer-join-vi.webp)

Không có mật khẩu quản trị: bấm **Dùng mã tham gia** rồi dán mã mà mục **Thêm máy** trên trang web của server đưa ra. Xem [Thêm máy tính](add-computers.md).

### Khi máy đã thuộc một server

![Máy thuộc một server, có địa chỉ ở Lunadesk](../images/this-computer-server-vi.webp)

- Phần này cho biết máy **Đã kết nối** với server hay chưa. **Mở trang web** mở trang của server.
- **Địa chỉ truy cập từ mọi nơi (Lunadesk)** là địa chỉ của server khi bạn ở bên ngoài. Mục này chỉ hiện khi server đã bật [truy cập từ bên ngoài](remote-access.md) và bạn đăng nhập server này trong ứng dụng bằng tài khoản quản trị. **Sao chép địa chỉ** để chép; điện thoại mở được bằng mã QR.
- **Dùng máy chủ khác** chuyển máy này sang server khác.
- **Rời máy chủ** xoá máy này khỏi danh sách của server. Người dùng của server không còn vào máy qua server được nữa. Các cài đặt khác giữ nguyên.

## Server trên máy này

Ở đây bạn cài server lên máy này và bật, tắt nó.

![Server đang chạy trên máy này](../images/this-computer-own-server-vi.webp)

- **Cài máy chủ trên máy này** cài server có sẵn trong file **Full**. Nếu không có nút này, nút **Tải máy chủ** dẫn tới chỗ tải. Các bước: [Dựng server](server-setup.md).
- **Mở trang web** mở trang của server.
- Công tắc tắt server sau khi hỏi lại. Mọi người đang kết nối qua server bị ngắt, và khởi động lại máy thì server vẫn tắt. Tài khoản, danh sách máy và cài đặt được giữ nguyên.

## Phiên bản, khởi động và chạy lại

![Phiên bản, khởi động và chạy lại](../images/this-computer-lunaris-vi.webp)

1. **Kiểm tra cập nhật** tìm phiên bản mới. Khi có, nút đổi thành **Cập nhật ngay**: xem [Cập nhật](install.md#cập-nhật).
2. **Khởi động cùng máy**: sau khi khởi động lại máy, vẫn kết nối được mà không cần mở Lunaris. Tắt nếu bạn muốn tự quyết định mỗi lần. Trên Mac và phần lớn máy Linux, việc chia sẻ bắt đầu khi bạn đăng nhập vào máy; trên Windows thì có ngay từ trước đó.
3. **Khởi động lại phần chia sẻ**: bấm **Khởi động lại** khi mọi thứ đã bật mà vẫn không kết nối được vào máy này. Các phiên đang mở sẽ kết thúc. Máy tính không bị khởi động lại.

## Tắt tất cả

Công tắc trong **Điều khiển bằng ID** chỉ dành cho ID. Để không ai vào được, kể cả người dùng của server:

1. Tắt **Cho phép điều khiển** ở khung bên trái.
2. Nếu còn cách khác để vào máy này, Lunaris hỏi lại trước. Bấm **Tắt**.

   ![Câu hỏi trước khi tắt tất cả](../images/this-computer-turn-off-vi.webp)

Các phiên đang mở kết thúc. Trang này hiện **Đang tắt điều khiển máy này**. Các cài đặt vẫn giữ nguyên.

![Đang tắt điều khiển máy này](../images/this-computer-all-off-vi.webp)

> **Cảnh báo:** Bạn không bật lại từ xa được. Phải có người ngồi tại máy này bấm **Bật**.

## Trên máy Mac: các quyền

Máy Mac hiện phần này cho tới khi macOS cho phép Lunaris chia sẻ máy:

![Quyền macOS chưa cho phép](../images/this-computer-mac-vi.webp)

Bấm **Mở Cài đặt hệ thống** rồi bật **Lunaris** trong danh sách. Các bước: [Mac: cho phép dùng màn hình, chuột và bàn phím](install.md#mac-cho-phép-dùng-màn-hình-chuột-và-bàn-phím).

## Nếu có trục trặc

- **Hiện không ai kết nối được vào máy này:** phần chia sẻ máy này của Lunaris không chạy. Bấm **Bật chia sẻ**.
- Cứ hiện mãi **Đang kết nối tới Lunadesk…**: kiểm tra mạng, rồi bấm **Khởi động lại** ở mục **Khởi động lại phần chia sẻ**.
- Xem thêm: [Khi gặp sự cố](troubleshooting.md).

## Chi tiết kỹ thuật

Những việc này đều làm được bằng dòng lệnh: `lunaris-agent status`, `lunaris-agent id --help`, `lunaris-agent set --help`. Xem [Dòng lệnh](command-line.md).
