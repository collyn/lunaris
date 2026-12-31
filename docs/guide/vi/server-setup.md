# Dựng server

Server Lunaris giữ danh sách máy tính của bạn và tài khoản của những người được dùng chúng. Server có trang web, nên bạn dùng máy của mình được cả từ trình duyệt.

## Bạn có cần server không?

Chỉ muốn vào một máy từ máy khác thì **không** cần server: dùng ID của máy đó, xem [Kết nối bằng ID](connect-by-id.md).

Nên có server khi bạn muốn:

- xem mọi máy trong một danh sách, trên ứng dụng và trên trình duyệt;
- cấp tài khoản riêng cho người khác, và quyết định ai được dùng máy nào;
- đổi cài đặt, cập nhật, khởi động lại các máy từ một chỗ;
- có cả máy RustDesk, Sunshine, RDP hoặc VNC trong cùng danh sách.

Hãy chọn một máy luôn bật: máy bàn ở nhà, máy chủ ở công ty, NAS hoặc máy chủ thuê. Máy đó tắt thì không ai dùng được server. Nếu đã có người dựng server cho bạn, đừng dựng thêm: hãy [đăng nhập vào server đó](sign-in.md).

## Trên Windows

1. Tải file cho Windows ở [trang tải về](https://github.com/collyn/lunaris/releases/latest) rồi chạy.
2. Ở câu hỏi **Bạn dùng Lunaris trên máy này để làm gì?**, chọn **Lập máy chủ Lunaris riêng**. Để nguyên **Dùng cả máy này để điều khiển và được điều khiển** nếu bạn cũng dùng Lunaris trên máy này.
3. Ở trang cuối, để nguyên **Tạo tài khoản quản trị ngay** rồi hoàn tất.
4. Trình duyệt mở trang của server. Làm tiếp phần [Tạo tài khoản đầu tiên](#tạo-tài-khoản-đầu-tiên).

Server chạy cùng Windows, kể cả khi chưa ai đăng nhập vào máy. Máy đã cài Lunaris rồi? Chạy lại bộ cài và chọn như trên.

## Trên Mac hoặc Linux, từ ứng dụng

1. Ở [trang tải về](https://github.com/collyn/lunaris/releases/latest), lấy file có chữ **Full** trong tên: file này có kèm server. Có bản cho Mac, Ubuntu và Debian, Fedora, và Arch.
2. Cài xong, mở Lunaris → **Máy này**.
3. Ở mục **Server trên máy này**, bấm **Cài máy chủ trên máy này** rồi xác nhận bằng quyền quản trị của máy.

   ![Mục Server trên máy này với nút Cài máy chủ trên máy này](../images/server-setup-app-set-up-vi.webp)

4. Lát sau, trang của server mở trong trình duyệt. Nếu lỡ đóng, bấm **Tạo tài khoản quản trị**.

   ![Server đang chạy và chưa có quản trị viên](../images/server-setup-app-create-account-vi.webp)

> **Lưu ý:** nếu nút ghi là **Tải máy chủ** thì bạn đã cài bản không kèm server. Hãy lấy bản **Full**.

## Tạo tài khoản đầu tiên

Trang đầu tiên của server mới dùng để tạo quản trị viên đầu tiên. Việc này chỉ làm được một lần.

![Trang đầu tiên của server mới](../images/server-setup-first-page-vi.webp)

1. **Mã thiết lập:** chứng minh server là của bạn, để người khác trong mạng không giành tạo trước. Nếu bộ cài hoặc ứng dụng tự mở trang này, mã đã được điền sẵn và ô này không hiện.
2. **Tên đăng nhập:** `admin`, hoặc tên bạn thích.
3. **Mật khẩu:** ít nhất 10 ký tự. Gõ lại ở ô **Nhập lại mật khẩu**.
4. Bấm **Tạo quản trị viên**. Bạn được đăng nhập luôn.

Sau đó trang hỏi bạn có muốn dùng server khi ở ngoài nhà hoặc ngoài công ty không. Làm ngay hay để sau đều được: xem [Truy cập từ bên ngoài](remote-access.md). Tiếp theo, hãy [thêm máy tính](add-computers.md).

### Mã thiết lập nằm ở đâu

Mã nằm trong một file trên server, chỉ quản trị viên của máy đọc được:

| Server cài | File |
|---|---|
| Trên Windows | `%ProgramData%\Lunaris\Server\setup_code.txt` |
| Trên Linux | `/var/lib/lunaris/setup_code.txt` |
| Trên Mac | `/Library/Application Support/Lunaris Server/setup_code.txt` |
| Trong Docker | `/data/setup_code.txt` trong container |
| Synology, Package Center | `setup_code.txt` trong thư mục chia sẻ **lunaris** |
| Synology, Docker | `docker/lunaris/data/setup_code.txt` |

Trên Linux: `sudo cat /var/lib/lunaris/setup_code.txt`.

## Trên NAS Synology

Cần DSM 7 trên NAS 64-bit. Tên các mục dưới đây là tên tiếng Anh trong DSM.

### Bằng Package Center

1. Vào **Package Center → Settings → General**, đặt *Trust Level* là **Any publisher**.
2. Vào **Package Center → Settings → Package Sources**, bấm **Add**: tên `Lunaris`, địa chỉ `https://lunadesk.net/synology/index.json`.
3. Vào **Package Center → Community**, chọn **Lunaris Server** rồi bấm **Install**.
4. Trình cài hỏi mật khẩu cho quản trị viên đầu tiên, `admin`. Nếu để trống, trang của server sẽ hỏi mã thiết lập.
5. Mở **Lunaris** trong menu chính của DSM và đăng nhập.

### Bằng Docker (Container Manager)

1. Trong **File Station**, tạo thư mục `lunaris` bên trong `docker`, rồi tạo thư mục `data` bên trong nó.
2. Vào **Container Manager → Project → Create**, chọn đường dẫn `/docker/lunaris` và dán [file docker-compose.yml này](https://github.com/collyn/lunaris/blob/main/scripts/packaging/docker/synology/docker-compose.yml).
3. Làm hết các bước, rồi mở `http://<địa chỉ NAS>:8090`.

Chi tiết về hai cách và về tường lửa của DSM: [Lunaris Server on a Synology NAS](https://github.com/collyn/lunaris/blob/main/docs/synology.md) (tiếng Anh).

## Chuyển hoặc sao lưu server

Mọi thứ server lưu giữ đều gói được vào một file.

1. Trên server cũ: **Quản trị → Server → Lưu trữ & sao lưu → Tải bản sao lưu**.
2. Dựng server mới như trên và tạo một tài khoản quản trị bất kỳ.
3. Trên server mới: **Lưu trữ & sao lưu → Chọn bản sao lưu…**, chọn file rồi bấm **Khôi phục**.
4. Đăng nhập bằng tài khoản của server cũ.

> **Cảnh báo:** file này chứa khoá của server và mật khẩu đã mã hoá. Hãy cất ở nơi an toàn.

Nếu server mới có địa chỉ khác, cần báo cho các máy: trên từng máy, mở **Máy này → Dùng máy chủ khác**. Xem thêm [Sao lưu và khôi phục](server-settings.md#sao-lưu-và-khôi-phục).

## Nếu chưa được

- **Không mở được trang.** Trên chính máy cài server, mở `http://localhost:8090`. Ở đó mở được mà máy khác thì không? Hãy dùng địa chỉ mạng của server, ví dụ `http://192.168.1.5:8090`, và cho phép cổng 8090 và 8443 trên tường lửa của máy đó.
- **"Sai mã thiết lập".** Đọc lại file: mã chỉ dùng cho đúng server tạo ra nó.
- **Trang lại hỏi đăng nhập.** Server đã có tài khoản.
- **Trình duyệt cảnh báo chứng chỉ** ở `https://…:8443`. Chứng chỉ này do server tự tạo. Chọn **Nâng cao** rồi tiếp tục.

## Máy không có màn hình: gói Linux, file đơn, Docker

**Ubuntu và Debian:**

```bash
sudo apt install ./lunaris-server_<phiên bản>_amd64.deb
sudo cat /var/lib/lunaris/setup_code.txt
```

**Linux bất kỳ có systemd:**

```bash
cd /tmp
curl -fL "https://github.com/collyn/lunaris/releases/latest/download/lunaris-server-linux-$(uname -m).tar.gz" | tar xz
sudo "./lunaris-server-linux-$(uname -m)/lunaris-server" install
```

**Docker:**

```bash
docker run -d --name lunaris-server -p 8090:8090 -p 8443:8443 -v lunaris-data:/data ghcr.io/collyn/lunaris-server:latest
docker exec lunaris-server cat /data/setup_code.txt
```

| Cổng | Dùng cho |
|---|---|
| TCP 8090 | trang web |
| TCP 8443 | trang web qua HTTPS, và các máy bạn thêm |
| UDP 3478 và 49160–49260 | chuyển tiếp hình khi hai máy không nối thẳng được |

Mọi chi tiết khác: [Lunaris server: install and run](https://github.com/collyn/lunaris/blob/main/docs/server.md) (tiếng Anh).
