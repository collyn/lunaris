# App kết nối bằng ID: kế hoạch

Trạng thái: Huy duyệt ngày 2026-12-27. Bước 1 (gọi bằng ID từ app và từ web,
không đăng nhập) và giao diện chung (mục 5, bước 1b) đã viết và chạy thử
trên máy dev, chưa phát hành.
Mockup: https://claude.ai/artifact/Gx3eQwZxPa5nQ7SySRKesz

## 1. Mục tiêu

Người chưa từng nghe tới "server" hay "agent" cài một app, đọc ID và mật khẩu
cho người kia, và được giúp trong vòng một phút. Giống thói quen TeamViewer /
RustDesk. Lunadesk đứng giữa để hai máy tìm thấy nhau. Server riêng vẫn còn,
là lựa chọn nâng cao.

## 2. Đã chốt

| Việc | Quyết định |
|---|---|
| Người điều khiển đăng nhập Lunadesk | Không cần |
| Relay | Dùng được, chưa giới hạn băng thông; giới hạn gói miễn phí để bản sau |
| Đúng mật khẩu | Vào luôn, không hỏi người ngồi máy (đã chốt 2026-12-10) |
| Máy đang bị điều khiển | Luôn thấy thanh báo có nút Ngắt |

Thay cho `id-access-plan.md` (lunaris-space) mục 5a "chỉ người đã đăng nhập"
và mục 6 "không relay".

## 3. Đã có và còn thiếu

Có: ID 12 số từ khoá Ed25519, bắt tay SPAKE2, kênh mã hoá, hub, agent, trình
xem trên web, app có màn hình chính, một gói cài cho mỗi hệ điều hành.

Thiếu: app chưa gọi được bằng ID; agent tắt chế độ ID và chỉ bật bằng khay
hoặc lệnh; hub bắt buộc vé đăng nhập; không relay; không file, không chat.

## 4. Không tài khoản mà vẫn an toàn

Đây là phần phải làm đúng trước, vì tài khoản đang gánh việc chống phá.

**Vấn đề.** Agent đếm lần sai mật khẩu gộp từ mọi nơi: 10 lần/giờ thì tạm
ngắt, 50 lần/ngày thì tắt hẳn. Khi ai cũng gọi được, một người lạ biết ID có
thể cố tình làm máy mất kết nối.

**Cách sửa.**

1. Mật khẩu tự sinh có 60 bit, không dò nổi, nên không cần ngắt chung nữa.
   Vẫn khoá theo máy gọi và theo địa chỉ mạng như hiện nay.
2. Mật khẩu tự đặt yếu hơn, nên vẫn có mức chung: quá mức thì chỉ nhận máy
   đã từng vào đúng mật khẩu, không tắt hẳn.
3. Mỗi app có khoá riêng, chính là khoá sinh ra ID của nó. Người gọi ký bằng
   khoá này, nên máy nhận biết "PC-HUY, ID 482…" thay vì một địa chỉ mạng.
   Tên do bên gọi tự khai, còn ID thì kiểm chứng được. Trình xem web dùng
   khoá lưu trong trình duyệt.
4. Hub giới hạn số lần gọi theo địa chỉ, theo ID gọi và ID nhận. Ký thêm một
   khoá mới là miễn phí, nên mức theo địa chỉ mới là mức chính.
5. Cho chặn một ID trên máy nhận. Chặn ID hay địa chỉ xấu trên toàn hệ thống
   nằm ở trang quản trị Lunadesk.
6. Người mới gọi lần đầu: máy nhận hiện cảnh báo lừa đảo với nút Ngắt ngay.

**Agent cũ.** "Mọi tài khoản đã đăng nhập" trên agent cũ không có nghĩa là
"người lạ". Hub chỉ chuyển người gọi không tài khoản tới agent khai báo hiểu
giao thức mới. Danh sách tài khoản được phép vẫn giữ nguyên cho ai đang dùng.

## 5. Các bước

Mỗi bước dùng được ngay và phát hành riêng.

### Bước 1. Gọi bằng ID từ app

- **Giao thức** (`id-protocol.md`, `id-handshake`): người gọi ký thử thách
  của hub; `incoming` mang ID người gọi; vé đăng nhập thành tuỳ chọn.
- **Hub**: nhận người gọi không vé, giới hạn như mục 4, khai báo phiên bản.
- **Agent**: bộ đếm mới, chặn ID, tên và ID người gọi trên thanh báo.
- **App**: đường kết nối ID (cạnh `agent::direct::connect` trong
  `client-qml/src/bridge.rs`), ô nhập ID và mật khẩu, danh sách gần đây, nhớ
  mật khẩu bằng kho khoá của hệ điều hành.
- **Màn hình chính mới** theo mockup. "Đăng nhập server" chuyển vào Cài đặt.
  Người đang dùng server mở app vẫn thấy danh sách máy như cũ.
- **Bật nhận kết nối** bằng công tắc trong app, qua kênh khay với agent.

Xong khi: hai máy khác mạng, không tài khoản, cài app rồi kết nối được trên
Windows, Linux, macOS.

### Bước 1b. Một giao diện chung

Một cửa sổ với menu bên trái (cửa sổ hẹp: chỉ còn biểu tượng, rất hẹp: thanh
dưới đáy):

- **Kết nối**: luôn mở đầu tiên. Bên trái là ID và mật khẩu của máy này; bên
  phải là ô nhập ID và ngay dưới đó một danh sách máy: các máy đã gọi bằng ID,
  rồi các máy của server đã đăng nhập, kể cả loại khác (VNC, RustDesk, RDP,
  Sunshine…, ghi rõ đi qua máy nào). Chưa đăng nhập thì có nút mở form.
- **Máy này**: ai đang kết nối, ID và mật khẩu, ai được gọi, tham gia và rời
  server, khởi động cùng máy, cập nhật, khởi động lại. App không tự ghi cấu
  hình: mọi thay đổi do lệnh `lunaris-agent` làm (`own_command.rs`), nên trên
  Windows sẽ hỏi quyền quản trị.
- **Cài đặt**: ngôn ngữ (mặc định theo máy), sáng tối, hình ảnh lúc bắt đầu.

Biểu tượng khay vẫn còn; "Máy này…" mở app tại **Máy này** bằng
link `lunaris://this-computer`. Cửa sổ quản lý cũ của khay chỉ hiện khi máy
không cài app.

Mỗi máy được mở trong một cửa sổ riêng mang tên máy đó
(`session_windows.rs`): một tiến trình `lunaris-client --session`, nhận phiên
và mật khẩu qua stdin. Màn hình chính vẫn dùng được để mở thêm máy; máy đang
mở có nút **Hiện cửa sổ**. Phiên lỗi thì màn hình chính báo kèm tên máy. Đóng
màn hình chính không ngắt các phiên đang mở.

### Bước 2. Relay

- Hub cấp thông tin TURN ngắn hạn cho hai đầu trong `ready`, tạo từ một khoá
  riêng cho chế độ ID (nhóm giả `id-access`). Hub không giữ khoá gốc.
- Relay: mức riêng cho nhóm này và đếm lưu lượng, để sau này giới hạn được.
- Agent và app nhận địa chỉ TURN trong phiên ID. Vẫn ưu tiên đi thẳng.

Xong khi: chặn UDP ở một đầu mà vẫn thấy hình qua TLS 443.

### Bước 3. Gửi file và chat

- Mở `files` và chat trong phiên ID, có công tắc riêng trên máy nhận.
- "Chỉ gửi file" ở màn hình chính: phiên không có hình.
- Dùng lại File Manager và cửa sổ chat đã có.

### Bước 4. Máy của tôi

- Đăng nhập Lunadesk (không bắt buộc) để gắn máy vào tài khoản rồi vào không
  cần mật khẩu. Máy kiểm tra khoá của người gọi, không tin riêng Lunadesk.
- Mật khẩu cố định cho máy không có người ngồi, chạy từ màn hình đăng nhập.

### Bước 5. Dễ dùng hết mức

- Bản chạy ngay không cần cài cho Windows. Hướng dẫn cấp quyền trên macOS
  ngay trong app. Đo thời gian từ tải về tới kết nối với người dùng thật.

## 6. Rủi ro

| Rủi ro | Cách giảm |
|---|---|
| Bị dùng để lừa đảo | Cảnh báo lần đầu, thanh báo, chặn ID, tên người gọi kèm ID thật |
| Phá máy người khác bằng cách gọi sai liên tục | Mục 4: không tắt hẳn vì người lạ |
| Chi phí relay tăng | Đi thẳng trước; đếm lưu lượng từ bước 2 |
| Hub dừng thì không ai kết nối được | Server riêng và kết nối cùng mạng không phụ thuộc hub |
| Wayland, macOS cần cấp quyền | App hướng dẫn ngay lúc bật, không để tới lúc kết nối |

## 7. Cần duyệt

1. Mockup màn hình chính và màn hình lần đầu.
2. Nhận kết nối **tắt** cho tới khi người dùng chọn ở màn hình đầu tiên.
3. Bắt đầu bằng bước 1, và chưa quảng bá cho người dùng thường trước khi có
   bước 2.
