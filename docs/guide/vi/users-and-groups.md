# Người dùng, nhóm và quyền

Tạo cho mỗi người một tài khoản riêng trên server, rồi dùng nhóm để quyết định họ được dùng máy nào. Việc này do quản trị viên làm trên trang web của server.

## Thêm một người

1. Trên trang web, mở **Quản trị**, rồi **Người dùng**.
2. Bấm **Thêm người dùng** (1).

   ![Danh sách người dùng: 1 thêm, 2 sửa, 3 xoá](../images/users-and-groups-users-vi.webp)

3. Nhập **Tên đăng nhập** và **Mật khẩu** ít nhất 10 ký tự.
4. Chọn **Vai trò**: **Người dùng** cho hầu hết mọi người, **Quản trị** cho người cùng trông coi server.
5. Bấm **Tạo người dùng**.

   ![Khung tạo người dùng mới](../images/users-and-groups-add-vi.webp)

6. Gửi cho người đó địa chỉ server, tên đăng nhập và mật khẩu.

Một **Người dùng** mới chưa thấy máy nào. Bước tiếp theo là đưa họ vào nhóm.

## Mỗi vai trò làm được gì

| Vai trò | Được dùng | Được thay đổi |
|---|---|---|
| **Người dùng** | Các máy trong nhóm của mình | Xác thực hai bước và các phiên đăng nhập của chính mình |
| **Chủ máy** của một nhóm | Các máy trong nhóm đó. Xem được ai đang kết nối, từ địa chỉ nào, và kết thúc được các phiên đó | Không đổi được cài đặt |
| **Quản trị** | Mọi máy | Tất cả: người dùng, nhóm, máy tính, server |

> **Mẹo:** Nên có thêm một tài khoản quản trị thứ hai. Nếu một người quên mật khẩu, người kia đặt lại được.

## Chọn ai được dùng máy nào

Nhóm gắn người với máy: ai ở trong nhóm thì dùng được mọi máy của nhóm.

1. Mở **Quản trị**, rồi **Nhóm**.
2. Bấm **Thêm nhóm**, nhập tên, ví dụ "Văn phòng", rồi bấm **Tạo nhóm**.
3. Bấm vào thẻ của nhóm (1) để mở.
4. Đánh dấu những người ở phần **Người dùng** (3) và các máy ở phần **Máy tính** (4).
5. Nếu có người trông coi các máy này, chọn họ làm **Chủ máy** (2). Chủ máy dùng được các máy mà không cần đánh dấu.
6. Bấm **Lưu thành viên** (5).

![Một nhóm: 1 thẻ nhóm, 2 chủ máy, 3 người dùng, 4 máy tính, 5 lưu](../images/users-and-groups-groups-vi.webp)

Một người có thể ở nhiều nhóm, một máy cũng vậy. Người bị đưa ra khỏi nhóm sẽ bị ngắt khỏi các máy của nhóm, kể cả khi đang kết nối.

Khi xoá một nhóm, người và máy vẫn còn, nhưng mọi người mất quyền dùng máy có được từ nhóm đó.

## Đặt mật khẩu mới cho một người

1. Trong **Quản trị**, **Người dùng**, bấm hình cây bút cạnh tên người đó.
2. Nhập mật khẩu mới vào ô **Mật khẩu mới (để trống nếu giữ nguyên)** (3).
3. Bấm **Lưu thay đổi**.

![Sửa một người dùng: 1 vai trò, 2 trạng thái, 3 mật khẩu mới, 4 nhóm](../images/users-and-groups-edit-vi.webp)

Người đó bị đăng xuất khỏi mọi nơi và đăng nhập lại bằng mật khẩu mới. Mọi người không tự đổi mật khẩu được mà phải nhờ quản trị viên. Quản trị viên cũng đổi mật khẩu của chính mình tại đây.

## Khoá một tài khoản

Dùng khi ai đó đi vắng hoặc đã nghỉ, mà sau này có thể còn cần tài khoản.

1. Bấm hình cây bút cạnh tên người đó.
2. Gạt tắt công tắc ở **Trạng thái** (2). Công tắc sẽ ghi **Đã khoá**.
3. Bấm **Lưu thay đổi**.

Các phiên của họ kết thúc ngay và họ không đăng nhập được nữa. Gạt bật lại (**Hoạt động**) để cho họ vào lại.

Để xoá hẳn tài khoản, bấm hình thùng rác bên cạnh. Việc này không hoàn tác được.

## Khi có người mất điện thoại

Tài khoản đã bật xác thực hai bước có nhãn **2FA**. Nếu người đó không còn điện thoại lẫn mã khôi phục:

1. Kiểm tra đúng là họ đang nhờ, ví dụ bằng cách gọi điện.
2. Bấm **Đặt lại 2FA** cạnh tên họ và xác nhận.

Họ bị đăng xuất khỏi mọi nơi, sau đó đăng nhập chỉ bằng mật khẩu. Họ có thể bật lại xác thực hai bước: xem [Tài khoản và xác thực hai bước](account-security.md).

## Nếu không được

- **Trang web không có mục Quản trị.** Tài khoản của bạn không phải quản trị viên.
- **Có người không thấy máy nào.** Họ chưa ở nhóm nào, hoặc nhóm của họ chưa có máy.
- **Bạn không khoá, không xoá được tài khoản của mình, cũng không bỏ được quyền quản trị của mình.** Phải nhờ một quản trị viên khác. Quản trị viên cuối cùng còn hoạt động luôn được giữ lại.
- **Chỉ cần cho vào một lần, không muốn tạo tài khoản.** Hãy gửi liên kết: [Mời người khác bằng liên kết](invites.md).
