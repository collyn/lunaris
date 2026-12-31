# Cài đặt, cập nhật, gỡ bỏ

Chỉ cần tải một file là có đủ: ứng dụng để điều khiển máy khác, và phần cho phép người khác điều khiển máy này. Mọi file đều nằm ở [trang tải về](https://github.com/collyn/lunaris/releases/latest).

## Chọn file nào

Lấy file dành cho máy của bạn trong bảng đầu tiên của trang tải về. `<version>` là số phiên bản.

| Máy của bạn | File |
|---|---|
| Windows 10 hoặc 11 | `Lunaris-<version>-Windows-Full-Setup.exe` |
| Mac dùng chip Apple (M1 trở lên) | `Lunaris-<version>-Mac-AppleSilicon-Full.zip` |
| Mac dùng chip Intel | `Lunaris-<version>-Mac-Intel-Full.zip` |
| Ubuntu 24.04, Debian 13 trở lên | `Lunaris-<version>-Ubuntu-Debian-Full.deb` |
| Fedora | `Lunaris-<version>-Fedora-Full.rpm` |
| Arch Linux | `Lunaris-<version>-Arch-Full.pkg.tar.zst` |

Máy Mac cần macOS 13 trở lên. Muốn biết máy dùng chip nào, mở menu Apple → **Giới thiệu về máy Mac này** (About This Mac).

**Full** nghĩa là có kèm server. Server chỉ được cài khi bạn yêu cầu. Các file khác:

| File | Dùng cho |
|---|---|
| cùng tên nhưng không có chữ **Full** | ứng dụng, không kèm server |
| `Lunaris-<version>-Windows.zip` | Windows, không cần bộ cài |
| `Lunaris-<version>-Linux.AppImage` | các bản Linux khác |
| `Lunaris-Server-…` | chỉ có server, cho máy luôn bật: xem [Dựng server](server-setup.md) |

## Windows

1. Mở file vừa tải. Windows hỏi quyền quản trị: chọn **Có** (Yes).
2. Bấm tiếp tới trang **Bạn dùng Lunaris trên máy này để làm gì?** rồi chọn.

   | Lựa chọn | Bạn có gì |
   |---|---|
   | **Điều khiển máy khác và cho điều khiển máy này (khuyên dùng)** | Đầy đủ. Khi bạn chưa bật trong Lunaris thì không ai vào được bằng ID. |
   | **Chỉ điều khiển máy khác** | Chỉ có ứng dụng. Không có gì chạy nền. |
   | **Chỉ cho điều khiển máy này** | Cho máy không có người ngồi. |
   | **Lập máy chủ Lunaris riêng** | Để quản lý nhiều máy và tài khoản. Máy này phải luôn bật. Xem [Dựng server](server-setup.md). |
   | **Tự chọn từng phần** | Danh sách các phần, mỗi phần có giải thích. |

3. Chọn thư mục, hoặc để nguyên, rồi cài.
4. Ở trang cuối, để nguyên dấu chọn **Mở Lunaris** rồi kết thúc.

Muốn đổi lựa chọn sau này, chạy lại bộ cài.

## Mac

1. Mở file zip vừa tải rồi kéo **Lunaris** vào thư mục **Ứng dụng** (Applications).
2. Mở Lunaris. Lần đầu macOS sẽ chặn, vì ứng dụng không lấy từ App Store. Hãy đóng thông báo đó.
3. Mở **Cài đặt hệ thống** (System Settings) → **Quyền riêng tư & Bảo mật** (Privacy & Security), cuộn xuống dòng nói về Lunaris rồi bấm **Vẫn mở** (Open Anyway) và xác nhận. Chỉ cần làm một lần.

### Mac: cho phép dùng màn hình, chuột và bàn phím

Chỉ cần khi máy Mac này được người khác điều khiển. Sau khi bạn bật **Cho phép điều khiển**, trang **Máy này** hiện phần sau:

![Hai quyền macOS cần bạn cho phép](../images/install-mac-permissions-vi.webp)

1. Ở dòng **Ghi màn hình & âm thanh hệ thống**, bấm **Mở Cài đặt hệ thống** (1) rồi bật **Lunaris** trong danh sách. Thiếu quyền này, người kia không thấy màn hình của bạn.
2. Làm tương tự ở dòng **Trợ năng (Accessibility)** (2). Thiếu quyền này, người kia thấy màn hình nhưng không dùng được chuột và bàn phím.

Phần này tự ẩn vài giây sau khi cả hai đã bật. Khi cập nhật Lunaris, bạn không phải cho phép lại.

## Linux

Mở cửa sổ dòng lệnh tại thư mục chứa file vừa tải và chạy dòng dành cho máy của bạn:

```bash
# Ubuntu, Debian
sudo apt install ./Lunaris-<version>-Ubuntu-Debian-Full.deb
# Fedora
sudo dnf install ./Lunaris-<version>-Fedora-Full.rpm
# Arch Linux
sudo pacman -U Lunaris-<version>-Arch-Full.pkg.tar.zst
```

Sau đó mở **Lunaris** từ menu ứng dụng.

**Bản Linux khác:** dùng file AppImage. Cho phép file chạy (`chmod +x Lunaris-<version>-Linux.AppImage`) rồi mở. File này không cài gì vào máy, nên nếu muốn máy *được điều khiển*, bạn cần cấp thêm [quyền dùng chuột và bàn phím](https://github.com/collyn/lunaris/blob/main/docs/agent.md#linux-host-x11-and-wayland).

## Lần mở đầu tiên

![Câu hỏi đầu tiên của ứng dụng](../images/install-first-start-vi.webp)

Chọn **Nhờ người khác giúp trên máy này** nếu có người sẽ điều khiển máy này, hoặc **Điều khiển máy khác**. Lúc nào cũng đổi được bằng công tắc **Cho phép điều khiển**. Xem tiếp [Bắt đầu nhanh](quick-start.md).

## Cập nhật

1. Mở Lunaris → **Máy này**. Phần **Lunaris** cho biết có phiên bản mới hay không. Bấm **Kiểm tra cập nhật** để xem lại ngay.

   ![Đã có phiên bản mới](../images/install-update-vi.webp)

2. Bấm **Cập nhật ngay**. Lunaris tải phiên bản mới, kiểm tra đúng là bản thật rồi cài. Máy có thể hỏi quyền quản trị. Các phiên đang mở có thể bị ngắt.
3. Đóng Lunaris rồi mở lại.

Nếu nút có tên **Mở trang phát hành** (Fedora, Arch, AppImage), hãy tải file mới ở đó và cài đè lên bản cũ. Cài đặt, ID và mật khẩu được giữ nguyên.

Nếu ứng dụng báo đã cài phiên bản mới nhưng phần chia sẻ vẫn chạy bản cũ, bấm **Khởi động lại** ở bên cạnh.

Các máy thuộc server riêng của bạn có thể cập nhật từ trang web của server: xem [Quản lý máy từ xa](manage-computers.md). Bản thân server được cập nhật riêng: xem [Cài đặt và cập nhật server](server-settings.md).

## Gỡ bỏ

- **Windows:** **Cài đặt** → **Ứng dụng** → **Lunaris** → **Gỡ cài đặt**. Server là một mục riêng, tên là **Lunaris Server**.
- **Mac:** ở trang **Máy này**, tắt **Khởi động cùng máy**. Sau đó bấm biểu tượng Lunaris trên thanh menu, chọn **Dừng chia sẻ máy này**, đóng ứng dụng rồi kéo nó từ thư mục **Ứng dụng** vào Thùng rác.
- **Ubuntu, Debian:** `sudo apt remove lunaris-agent`
- **Fedora:** `sudo dnf remove lunaris-agent`
- **Arch Linux:** `sudo pacman -R lunaris-agent`
- **AppImage:** tắt **Cho phép điều khiển** và **Khởi động cùng máy**, rồi xoá file.

Nếu máy đang thuộc một server, hãy bấm **Rời máy chủ** ở trang **Máy này** trước, nếu không máy vẫn nằm trong danh sách của server.

> **Lưu ý:** Cài đặt, ID và mật khẩu vẫn còn trên máy. Cài lại Lunaris thì chúng được dùng tiếp.

## Chi tiết kỹ thuật

Cài không cần hỏi, các lệnh và nơi lưu cài đặt: [Installing the agent](https://github.com/collyn/lunaris/blob/main/docs/agent.md) (tiếng Anh). Trang của mỗi bản phát hành cũng ghi cách tự kiểm tra file tải về.
