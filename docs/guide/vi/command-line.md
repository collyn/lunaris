# Dòng lệnh

Mọi việc trong Lunaris đều làm được bằng ứng dụng và trang web. Các lệnh dưới đây dành cho máy không có màn hình, cho script, và khi không vào được trang.

Có hai chương trình: `lunaris-agent` trên mỗi máy cho điều khiển, và `lunaris-server` trên máy chạy server. Cả hai đều có `--help`.

## Chương trình nằm ở đâu

| Hệ điều hành | lunaris-agent | lunaris-server |
|---|---|---|
| Linux | `lunaris-agent` trong terminal | `lunaris-server`, đa số lệnh cần `sudo` |
| Windows, terminal mở bằng quyền quản trị | `"C:\Program Files\Lunaris Agent\lunaris-agent.exe"` | `lunaris-server.exe` trong thư mục đã cài server |
| Mac | `/Applications/Lunaris.app/Contents/MacOS/lunaris-agent` | `/usr/local/bin/lunaris-server`, kèm `sudo` |

> **Lưu ý:** trên Windows, và trên máy Linux không có desktop, Lunaris chạy như một dịch vụ của hệ thống. Ở đó hãy thêm `--system` vào mọi lệnh `lunaris-agent`, và chạy bằng quyền quản trị hoặc `sudo`. Ví dụ: `sudo lunaris-agent status --system`.

## lunaris-agent: xem, tham gia, rời server

| Lệnh | Tác dụng |
|---|---|
| `lunaris-agent status` | Cho biết server, có đang kết nối không, các địa chỉ và cài đặt. |
| `lunaris-agent status --show-password` | Như trên, kèm mật khẩu truy cập. |
| `lunaris-agent --join MÃ` | Tham gia server bằng mã tham gia lấy ở **Thêm máy**. |
| `lunaris-agent --connect URL --user TÊN` | Tham gia server bằng cách đăng nhập tài khoản quản trị. Mật khẩu được đọc từ đầu vào chuẩn. |
| `lunaris-agent leave` | Đưa máy này ra khỏi server. |
| `lunaris-agent update --check` | Cho biết có phiên bản mới hơn không. |
| `lunaris-agent update` | Cài phiên bản mới. Nếu không tự cài được, lệnh chỉ chỗ tải. |
| `lunaris-agent --version` | Cho biết phiên bản. |

Ví dụ, một máy Linux không có desktop tham gia server:

```bash
sudo lunaris-agent --system --join LJ1.…
```

Người dùng khác trên máy có thể thấy dòng lệnh bạn gõ. `--join -` đọc mã từ đầu vào chuẩn, còn `--join @FILE` đọc từ file.

## lunaris-agent: ID

| Lệnh | Tác dụng |
|---|---|
| `lunaris-agent id status` | Cho biết ID, đang bật hay tắt, và ai được kết nối. |
| `lunaris-agent id on` / `off` | Bật hoặc tắt điều khiển bằng ID. |
| `lunaris-agent id password random` | Tạo mật khẩu mới. |
| `lunaris-agent id password -` | Đọc mật khẩu bạn chọn từ đầu vào chuẩn, ít nhất 12 ký tự. |
| `lunaris-agent id guests on` / `off` | Người có ID và mật khẩu có được kết nối mà không cần tài khoản Lunadesk không. |
| `lunaris-agent id claim` | In ra một link. Mở link khi đã đăng nhập Lunadesk thì tài khoản đó được kết nối. Dùng một lần, trong 10 phút. |
| `lunaris-agent id allow MÃ` | Cho một tài khoản kết nối, bằng mã tài khoản. |
| `lunaris-agent id forget TÀI_KHOẢN` | Bỏ một tài khoản khỏi danh sách; `all` là bỏ hết. |
| `lunaris-agent id block ID` / `unblock ID` | Chặn hẳn một ID, hoặc bỏ chặn. |
| `lunaris-agent id files on` / `off` | Gửi file trong phiên bằng ID. |
| `lunaris-agent id clipboard on` / `off` | Dùng chung bộ nhớ tạm trong phiên bằng ID. |
| `lunaris-agent id ask-new on` / `off` | Có hỏi người ngồi ở máy khi có người lạ vào không. |
| `lunaris-agent id new-id` | Tạo ID mới. ID cũ không dùng được nữa. |

Ý nghĩa của các cài đặt này: [Máy này: ai được kết nối](this-computer.md).

## lunaris-agent: cài đặt

`lunaris-agent set KHOÁ GIÁ_TRỊ` đổi một cài đặt. Đổi xong, hãy [khởi động lại agent](#khởi-động-lại-agent).

| Khoá | Giá trị | Là gì |
|---|---|---|
| `remote-control` | `on`, `off` | Mọi cách điều khiển máy này: bằng ID, qua server và trực tiếp |
| `name` | chữ | Tên máy trên server |
| `autostart` | `on`, `off` | Tự khởi động |
| `server-sessions` | `trusted`, `ask` | Có hỏi người ngồi ở máy khi có phiên qua server không |
| `approve-mode` | `password`, `click`, `password-click` | Kết nối trực tiếp được cho vào bằng cách nào |
| `clipboard` | `on`, `off` | Dùng chung bộ nhớ tạm |
| `file-transfer` | `on`, `off` | Gửi file |
| `file-access` | `home`, `full` | Chỉ file trong thư mục cá nhân, hay cả ổ đĩa |
| `direct` | `on`, `off` | Kết nối trực tiếp, không qua server |
| `direct-port` | 1024–65535 | Cổng của kết nối trực tiếp, thường là 8091 |
| `password` | `random`, `-` | Mật khẩu truy cập: tạo ngẫu nhiên, hoặc đọc từ đầu vào chuẩn (12 đến 128 ký tự) |
| `rustdesk` | `on`, `off` | Chương trình RustDesk có được kết nối vào máy này không |
| `rustdesk-port` | số | Cổng cho RustDesk, thường là 21128 |
| `server-update` | `allow`, `deny` | Quản trị viên có được cập nhật Lunaris trên máy này từ trang web không |
| `server-restart` | `allow`, `deny` | Người được dùng máy này có được khởi động lại nó từ trang web không |

Ví dụ:

```bash
lunaris-agent set file-transfer off
lunaris-agent set password random
```

Các khoá còn lại: `lunaris-agent set --help`.

### Khởi động lại agent

| Hệ điều hành | Lệnh |
|---|---|
| Linux có desktop | `systemctl --user restart lunaris-agent` |
| Linux không có desktop | `sudo systemctl restart lunaris-agent-system` |
| Windows, PowerShell quyền quản trị | `Restart-Service LunarisAgentService` |
| Mọi máy, trong ứng dụng | **Máy này → Khởi động lại phần chia sẻ** |

> **Cảnh báo:** các phiên đang mở với máy này sẽ kết thúc.

## lunaris-server

| Lệnh | Tác dụng |
|---|---|
| `lunaris-server install` | Cài server thành dịch vụ và chạy luôn. `--port 9000` để chọn cổng khác. |
| `lunaris-server status` | Cho biết server có đang chạy không. |
| `lunaris-server backup FILE.tar.gz` | Lưu mọi thứ vào một file, kể cả khi server đang chạy. |
| `lunaris-server restore FILE.tar.gz` | Khôi phục từ bản sao lưu. Hãy dừng server trước. |
| `lunaris-server reset-ports` | Bỏ các cổng đã đặt trên trang web. Sau đó khởi động lại server. |
| `lunaris-server import THƯ_MỤC` | Lấy tài khoản và máy tính từ thư mục dữ liệu của một server từng chạy bằng tay. Hãy dừng dịch vụ trước. |
| `lunaris-server uninstall` | Gỡ server, giữ lại dữ liệu. |
| `lunaris-server uninstall --purge` | Gỡ server **và xoá hết dữ liệu**. |
| `lunaris-server version` | Cho biết phiên bản. |

> **Lưu ý:** nếu cài bằng gói `.deb`, hãy gỡ bằng `sudo apt remove lunaris-server`; `apt purge` thì xoá cả dữ liệu.

Ví dụ sao lưu và khôi phục trên Linux:

```bash
sudo lunaris-server backup /root/lunaris-backup.tar.gz

sudo systemctl stop lunaris-server
sudo lunaris-server restore /root/lunaris-backup.tar.gz
sudo systemctl start lunaris-server
```

### Chạy, dừng và xem server

| Hệ điều hành | Dừng | Chạy | Nhật ký |
|---|---|---|---|
| Linux | `sudo systemctl stop lunaris-server` | `sudo systemctl start lunaris-server` | `journalctl -u lunaris-server` |
| Windows, quyền quản trị | `net stop LunarisServer` | `net start LunarisServer` | `%ProgramData%\Lunaris\Server\server.log` |
| Docker | `docker stop lunaris-server` | `docker start lunaris-server` | `docker logs lunaris-server` |
| Mac | trong ứng dụng: **Máy này** | trong ứng dụng: **Máy này** | `/Library/Logs/lunaris-server.log` |

Chi tiết hơn (tiếng Anh): [agent](https://github.com/collyn/lunaris/blob/main/docs/agent.md) và [server](https://github.com/collyn/lunaris/blob/main/docs/server.md).
