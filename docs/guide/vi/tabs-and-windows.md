# Tab và cửa sổ

Ứng dụng có thể mở mỗi máy trong một cửa sổ riêng, hoặc mở tất cả thành các tab trong một cửa sổ. Cách nào cũng cho phép bạn mở nhiều máy cùng lúc.

## Chọn tab hay cửa sổ

1. Bấm **Cài đặt** trong ứng dụng.
2. Ở phần **Phiên kết nối**, tìm mục **Mở máy từ xa bằng**.
3. Chọn **Cửa sổ riêng** hoặc **Tab trong cửa sổ này**.

![Mục chọn mở máy bằng cửa sổ hay tab](../images/tabs-and-windows-choose-vi.webp)

| Lựa chọn | Hợp khi |
|---|---|
| **Cửa sổ riêng** (mặc định) | Bạn muốn đặt các máy cạnh nhau, hoặc mỗi máy trên một màn hình |
| **Tab trong cửa sổ này** | Bạn mở nhiều máy mà màn hình ít chỗ |

Lựa chọn áp dụng từ máy bạn mở tiếp theo. Các máy đang mở giữ nguyên.

## Dùng các tab

![Ba máy đang mở thành tab](../images/tabs-and-windows-tabs-vi.webp)

1. Tab Lunaris: quay về danh sách máy tính.
2. Một máy khác đang mở. Bấm vào tab để chuyển sang máy đó.
3. Máy bạn đang xem. Kéo tab sang ngang để đổi thứ tự.
4. Dấu chéo kết thúc phiên của máy đó. Bấm nút giữa của chuột lên tab cũng vậy.

Chấm trên tab màu xanh khi đã có hình của máy, màu cam khi đang kết nối.

Máy ở tab phía sau vẫn giữ kết nối, nhưng bạn chỉ nghe tiếng của máy đang xem, và chỉ máy đó nhận bàn phím và chuột của bạn.

## Mở thêm một máy

Nếu dùng tab, bấm tab Lunaris trước. Nếu dùng cửa sổ, quay lại cửa sổ chính. Sau đó bấm **Kết nối** ở một máy khác.

![Danh sách máy tính khi đang mở ba máy](../images/tabs-and-windows-home-vi.webp)

Máy đang mở có nút **Hiện cửa sổ** thay cho **Kết nối**. Nút này đưa tab hoặc cửa sổ của máy lên trước, không mở thêm lần nữa.

Bạn mở được tối đa 16 máy bằng tab. Nhiều hơn thì máy tiếp theo mở bằng cửa sổ. [Ứng dụng mở riêng](application-windows.md) không bao giờ thành tab.

## Toàn màn hình

Bấm **Toàn màn hình** trên thanh điều khiển ở phía trên hình. Khi đó hàng tab được ẩn đi. Bấm **Thoát toàn màn hình** cũng trên thanh này để hiện lại. Trang [Điều khiển máy tính](session.md) nói rõ hơn về thanh điều khiển.

## Đóng

- **Một máy:** bấm dấu chéo trên tab, đóng cửa sổ của máy, hoặc bấm **Kết thúc phiên** trên thanh điều khiển.
- **Cửa sổ chính đang có tab:** ứng dụng hỏi lại trước, vì mọi máy trong các tab sẽ bị ngắt kết nối.
- **Cửa sổ chính khi các máy mở bằng cửa sổ riêng:** cửa sổ của các máy vẫn còn.

![Câu hỏi trước khi đóng cửa sổ có tab](../images/tabs-and-windows-close-vi.webp)

Kết thúc phiên chỉ ngắt kết nối của bạn. Máy kia vẫn bật và các chương trình trên đó vẫn chạy.

## Mở phiên từ trang web

Bạn có thể tìm máy trên trang web rồi điều khiển bằng ứng dụng.

1. Trên trang web, bấm mũi tên cạnh **Kết nối** rồi chọn **Mở bằng ứng dụng Lunaris**. Ở chế độ Đơn giản, mục này nằm trong menu ba chấm.
2. Nếu trình duyệt hỏi có mở Lunaris không, hãy cho phép.
3. Lần đầu, ứng dụng hỏi bạn có muốn kết nối tới server này không.

   ![Ứng dụng hỏi về liên kết từ một server chưa biết](../images/tabs-and-windows-link-vi.webp)

4. Kiểm tra địa chỉ server rồi bấm **Kết nối**.

Nếu đánh dấu **Luôn tin cậy máy chủ này**, các liên kết từ server này sẽ kết nối ngay không cần hỏi, clipboard và truyền file đều dùng được. Nếu không đánh dấu, cả hai sẽ tắt trong phiên này.

Nếu ứng dụng đang chạy, máy mở bằng cửa sổ hoặc tab đúng như bạn đã chọn trong cài đặt. Nếu chính liên kết khởi động ứng dụng, phiên dùng luôn cửa sổ đó và ứng dụng đóng lại khi phiên kết thúc. Phiên mở theo cách này dùng cài đặt stream của trang web.

> **Cảnh báo:** chỉ bấm **Kết nối** khi chính bạn đã mở liên kết.

## Nếu không được

| Bạn thấy | Cách xử lý |
|---|---|
| **Ứng dụng Lunaris không mở** (trang web) | Cho phép mở trong trình duyệt, hoặc bấm **Tải ứng dụng Lunaris** để cài, rồi bấm **Thử lại** |
| **Không dùng được liên kết này: có thể nó đã hết hạn…** | Mỗi liên kết chỉ dùng được một lần trong thời gian ngắn. Hãy mở lại từ trang web |
| **Kết nối bằng tài khoản khác?** | Liên kết dành cho tài khoản khác với tài khoản bạn đã tin cậy. Chỉ tiếp tục nếu chính bạn dùng cả hai tài khoản |
| Máy mở bằng cửa sổ chứ không phải tab | Máy đã mở trước khi bạn đổi cài đặt, đó là một ứng dụng mở riêng, hoặc đã có 16 tab |
