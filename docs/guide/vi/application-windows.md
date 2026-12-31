# Mở riêng một ứng dụng

Bạn có thể mở riêng một chương trình của máy ở xa thay vì cả màn hình. Cửa sổ của nó nằm trên desktop của bạn, cạnh các cửa sổ khác.

Tính năng này dùng trong ứng dụng Lunaris, với các máy thuộc một server. Nó không dùng được với máy kết nối bằng ID, và cũng không dùng được với máy RustDesk, Sunshine, RDP và VNC.

## Mở một ứng dụng

1. Trên thẻ của máy, bấm mũi tên (1) bên cạnh **Kết nối**.
2. Chọn **Mở một ứng dụng…** (2).
3. Chọn ứng dụng.

![Menu bên cạnh nút Kết nối, có mục Mở một ứng dụng](../images/application-windows-menu-vi.webp)

![Danh sách ứng dụng của một máy](../images/application-windows-list-vi.webp)

1. Các ứng dụng do quản trị viên đưa vào danh sách. Bạn chọn ứng dụng nào, Lunaris khởi động ứng dụng đó.
2. **Đang mở trên máy đó**: những cửa sổ đang mở trên máy ở xa ngay lúc này. Chọn một cửa sổ để đưa nó sang máy bạn. Mũi tên vòng tròn để xem lại danh sách.
3. **Thêm** đưa thêm một chương trình vào danh sách. Chỉ quản trị viên thấy nút này.
4. **Quản lý ứng dụng** để sửa danh sách. Chỉ quản trị viên sửa được.

### Từ trang web

Trang web có danh sách giống như vậy: bấm mũi tên bên cạnh **Kết nối** rồi chọn **Mở một ứng dụng…**. Ở chế độ **Đơn giản**, mở menu ba chấm rồi chọn **Mở một ứng dụng**.

![Danh sách ứng dụng trên trang web](../images/application-windows-web-vi.webp)

Ứng dụng luôn mở trong ứng dụng Lunaris, nên máy bạn phải cài Lunaris. Xem [Cài đặt, cập nhật, gỡ bỏ](install.md).

## Làm việc với cửa sổ

- Di chuyển, kéo to nhỏ hoặc phóng to như mọi cửa sổ khác. Cửa sổ trên máy ở xa đổi kích thước theo.
- Hộp thoại và các cửa sổ khác của chương trình mở thành cửa sổ riêng.
- Đóng cửa sổ là đóng cửa sổ của chương trình trên máy ở xa. Nếu chương trình hỏi có lưu không, hãy trả lời. Nếu nó chưa đóng, hãy đóng thêm lần nữa: cửa sổ trên máy bạn chắc chắn sẽ đóng.
- F11 để xem toàn màn hình.
- Không có thanh công cụ ở trên như phiên bình thường.

Khi trò chơi hoặc video trong chương trình chiếm cả màn hình, Lunaris sẽ hiện cả màn hình đó. Xong rồi cửa sổ sẽ trở lại.

Cài đặt hình và tiếng bạn đổi cho cửa sổ ứng dụng được nhớ riêng, không lẫn với cài đặt khi xem cả màn hình.

## Đưa một chương trình vào danh sách

Bạn cần là quản trị viên.

1. Mở danh sách ứng dụng rồi bấm **Thêm**.
2. Chọn một chương trình ở mục **Đang mở** hoặc **Đã cài đặt**. Ô **Tìm chương trình…** tìm trong cả hai mục.

![Thêm một chương trình của máy ở xa](../images/application-windows-add-vi.webp)

Chương trình có ngay trong danh sách, cho tất cả những ai được dùng máy này. Mỗi danh sách chứa được 100 ứng dụng.

Nếu không thấy chương trình, bấm **Không có trong danh sách? Nhập đường dẫn** rồi điền vào mẫu bên dưới. Trên trang web, đó là **Nhập đường dẫn**, trong cài đặt của máy, mục **Ứng dụng**.

## Sửa hoặc bỏ một ứng dụng

1. Mở danh sách rồi bấm **Quản lý ứng dụng**.
2. Bấm biểu tượng bút chì để sửa, hoặc thùng rác để bỏ khỏi danh sách. Chương trình vẫn còn trên máy đó.
3. Sửa xong, bấm **Lưu**.

![Mẫu thông tin của một ứng dụng](../images/application-windows-edit-vi.webp)

| Ô | Nhập gì |
|---|---|
| **Tên** | Tên mà mọi người nhìn thấy. |
| **Chương trình** | Chương trình nằm ở đâu trên máy ở xa. |
| **Tham số** | Những gì đưa cho chương trình khi khởi động, ví dụ một file cần mở. Thường để trống. |
| **Chạy trong thư mục** | Thư mục mà chương trình bắt đầu. Thường để trống. |
| **Chương trình khác** | Chỉ cần cho launcher: có chương trình khi chạy lại mở một chương trình thứ hai, và chính chương trình đó mới hiện cửa sổ. Nhập tên file của nó vào đây. Nếu có nhiều, ngăn cách bằng dấu phẩy. |

Trên trang web, **Quản lý ứng dụng** mở cài đặt của máy. Ở đó, chưa bấm **Lưu danh sách ứng dụng** thì chưa có gì thay đổi. **Hoàn tác** để trở về như cũ.

## Dùng được với máy nào

| Máy ở xa | Cần có |
|---|---|
| Windows | Không cần gì thêm. |
| Mac | Lunaris phải được cấp quyền **Trợ năng** (Accessibility) trong cài đặt hệ thống của máy Mac. |
| Linux dùng KDE Plasma | Không cần gì thêm. |
| Linux dùng GNOME | Extension của Lunaris. Nó được cài cùng Lunaris. Sau lần cài đầu, có thể phải đăng xuất rồi đăng nhập lại một lần. |
| Desktop Linux khác | Phải chạy trên X11. |

## Nếu không được

- **Không thấy Mở một ứng dụng… trong menu.** Máy đang ngoại tuyến, hoặc là loại máy khác (RustDesk, Sunshine, RDP, VNC).
- **"Ứng dụng mở riêng được trên máy Windows, macOS và Linux…"** Desktop của máy đó không hỗ trợ, hoặc máy Mac chưa cấp quyền. Xem bảng ở trên.
- **"Chưa có ứng dụng nào."** Quản trị viên chưa thêm ứng dụng. Bạn vẫn mở được những gì ở mục **Đang mở trên máy đó**.
- **Chương trình chạy nhưng không có cửa sổ.** Có thể đó là một launcher. Hãy nhập chương trình hiện cửa sổ vào ô **Chương trình khác**.
- **Bấm trên trang web mà không có gì mở ra.** Hãy cài ứng dụng Lunaris, và cho phép trình duyệt mở nó khi được hỏi.
