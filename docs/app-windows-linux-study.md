# Cửa sổ app trên host Linux: nghiên cứu (2026-12-13)

Mục tiêu: chế độ app windows (mỗi cửa sổ một video track, input theo
`window_id`, hộp thoại qua `app_popups.rs`) chạy được khi host là Linux,
giống host Windows hiện nay (WGC + helper).

## 1. Hiện trạng trong code

| Phần | Windows | Linux bây giờ |
|---|---|---|
| Danh sách app, cửa sổ, khởi chạy (`agent/src/apps.rs`) | `mod platform` dùng Win32 | `mod platform` rỗng, `launch` trả lỗi "only offered by Windows hosts" |
| Chụp từng cửa sổ (lunaris-media) | `windows_wgc.rs` + `wgc_helper.rs` | chưa có; chỉ có toàn màn hình: portal/PipeWire (`linux_wayland.rs`), KMS (`linux_drm.rs`), XShm (`linux_x11.rs`), NvFBC |
| Input | SendInput theo toạ độ cửa sổ | uinput (Wayland) / XTest (X11), toạ độ cả màn hình |
| Hộp thoại | `app_popups.rs` (slot popup0..2) | dùng lại được, độc lập nền tảng |

Điểm thuận lợi: `run_pipewire_loop` trong `linux_wayland.rs` nối vào PipeWire
daemon mặc định (`connect_rc(None)`) với một `node_id`. Một stream do KWin
hoặc Mutter tạo ra cũng chỉ là một node PipeWire, nên cả phần nhận DMA-BUF
zero-copy và encode dùng lại nguyên được; chỉ phần xin node là mới.

Agent Linux chạy như user service trong phiên desktop, nên không cần helper
kiểu session 0 như Windows.

## 2. Mỗi môi trường desktop một đường

### 2.1 KDE Plasma (Wayland) — máy dev chạy Plasma 6.6.6

- **Danh sách và quản lý cửa sổ:** script KWin nạp qua D-Bus
  `org.kde.KWin /Scripting loadScript`. Đã thử trên máy dev (script chỉ đọc):
  `workspace.stackingOrder` trả về mỗi cửa sổ `internalId` (UUID), `caption`,
  `pid`, `desktopFileName`, `frameGeometry` (toạ độ logic, có số lẻ khi scale),
  `minimized`, `fullScreen`, `active`, `transientFor`, `dialog`,
  `skipTaskbar`. Script cũng đặt được `frameGeometry` (resize), `minimized`,
  `workspace.activeWindow` (đưa lên trước), `closeWindow()`.
  Script gọi ngược agent bằng `callDBus`.
- **Video từng cửa sổ:** giao thức Wayland `zkde_screencast_unstable_v1`
  `stream_window(uuid)` → sự kiện `created(node)` là node PipeWire. Đây là
  giao thức bị hạn chế: KWin chỉ cho chương trình có file `.desktop` khai
  `X-KDE-Wayland-Interfaces=zkde_screencast_unstable_v1` với `Exec` trùng
  đường dẫn chương trình. Sunshine làm đúng như vậy
  (`/usr/share/applications/dev.lizardbyte.app.Sunshine.kwin.desktop`), nên
  gói Lunaris chỉ cần cài thêm một file như thế. Không có hộp thoại hỏi.
- **Input:** `org_kde_kwin_fake_input` (cũng xin qua file `.desktop`) nhận
  toạ độ tuyệt đối toàn cục; đổi từ toạ độ cửa sổ bằng `frameGeometry`. Hoặc
  giữ uinput hiện có với cùng phép đổi toạ độ. Như Windows: đưa cửa sổ lên
  trước khi click.
- **Rủi ro chính:** stream một cửa sổ KHÔNG gồm menu, tooltip, hộp thoại con
  (KDE bug 448294, đóng "INTENTIONAL"; bug 469793 cùng ý). Hộp thoại đã đi
  slot popup riêng, nhưng menu chuột phải, menu thả xuống, tooltip thì phải
  xử lý: stream riêng popup (nếu `stream_window` nhận UUID của popup) rồi ghép
  trên GPU, hoặc gửi thành cửa sổ không viền đặt đúng chỗ ở client (OpenUU
  làm kiểu này với kind POPUP/MENU), hoặc chuyển sang `stream_region` của
  vùng cửa sổ khi đang có popup. Cần thử trước khi chọn.
- **Đã thử trên máy dev (KWin 6.6.6, 2026-12-13):**
  - Không có file `.desktop` cấp quyền: KWin không đưa global
    `zkde_screencast_unstable_v1` cho chương trình. Có file (`Exec` = đường
    dẫn chương trình, `X-KDE-Wayland-Interfaces=zkde_screencast_unstable_v1`):
    global version 5, `stream_window(uuid)` trả `created(node)` ngay.
  - Ra hình đúng kích thước cửa sổ cho: cửa sổ đang dùng (1536x829), cửa sổ
    bị che (680x528, đủ nội dung) và cả cửa sổ đang thu nhỏ (1290x688).
  - Số trong `created` là id node; để nối từ bên ngoài phải dùng
    `object.serial` của node (gst `pipewiresrc target-object=<serial>`).
    Lunaris nối bằng `run_pipewire_loop(node_id)` cần kiểm tra lại id hay serial.
  - Chưa thử: menu (cần mở menu trên máy thật).
  - Cảnh báo: `pipewiresrc` không có `target-object` tự nối vào webcam mặc
    định; lần thử đầu làm webcam USB treo và kéo PipeWire, WirePlumber kẹt
    theo. Code thật không bao giờ nối PipeWire mà không có đích.

### 2.2 GNOME (Wayland)

- **Video:** D-Bus riêng của Mutter `org.gnome.Mutter.ScreenCast`
  `Session.RecordWindow({"window-id": t})` (API version ≥ 2) → node PipeWire.
  Không qua portal, không hỏi, nhưng GNOME hiện biểu tượng đang chia sẻ màn
  hình.
- **Input:** `org.gnome.Mutter.RemoteDesktop`, phiên ScreenCast gắn với phiên
  RemoteDesktop; `NotifyPointerMotionAbsolute(stream, x, y)` nhận toạ độ trong
  stream của cửa sổ, Mutter tự đổi. Phải `Start` phiên RemoteDesktop chứ không
  phải phiên ScreenCast.
- **Vướng:** không có cách lấy `window-id` và danh sách cửa sổ:
  `org.gnome.Shell.Introspect` bị giới hạn cho chương trình trong danh sách
  của GNOME. OpenUU giải bằng một GNOME Shell extension đi kèm (D-Bus
  `org.openuu.GnomeBridge`). Lunaris cũng phải làm extension: người dùng
  phải bật nó, và trên Wayland extension mới chỉ chạy sau khi đăng nhập lại.
  Mutter ghi rõ hai API này là riêng, có thể đổi giữa các bản.
- Popup: Mutter cũng không đưa popup vào stream cửa sổ (issue mutter 795).
- Chưa thử được: máy dev có gnome-shell 50.1 nhưng phiên đang chạy là KDE.

### 2.3 X11 (Mint Cinnamon trên laptop .69, mọi WM X11)

- **Danh sách:** `_NET_CLIENT_LIST`, `_NET_WM_PID`, `WM_CLASS`,
  `_NET_WM_STATE` (fullscreen, hidden), `WM_TRANSIENT_FOR`,
  `_NET_WM_WINDOW_TYPE`.
- **Video:** `XCompositeRedirectWindow` + `XCompositeNameWindowPixmap`, rồi
  `XShmGetImage` từ pixmap mỗi khung (chụp được cả khi bị che, như OpenUU);
  cắt `_GTK_FRAME_EXTENTS` (bóng của GTK). Bước sau có thể đổi sang
  GLX/EGL texture-from-pixmap để khỏi copy qua CPU.
- **Input:** XTest đang có, cộng toạ độ gốc cửa sổ; `_NET_ACTIVE_WINDOW` để
  đưa lên trước, `_NET_MOVERESIZE_WINDOW`, `_NET_CLOSE_WINDOW`.
- Menu là cửa sổ `override_redirect` riêng: cùng vấn đề popup như trên.
- Không cần quyền gì thêm; dễ làm nhất.

### 2.4 wlroots và Hyprland

`ext-image-copy-capture-v1` + nguồn `ext-foreign-toplevel` (Sway khoảng
1.11–1.12, Hyprland 0.5x; các bảng tương thích chưa khớp nhau). Hyprland còn
`hyprland-toplevel-export-v1`. Ít người dùng Lunaris dùng; để sau.

### 2.5 Phương án khác: compositor riêng không màn hình

Chạy app trong một compositor headless của Lunaris (kiểu WSLg dùng Weston
RAIL, hay Xpra cho X11): có đủ buffer, popup, input theo từng surface, chạy
giống nhau trên mọi desktop. Không chọn, vì: app chỉ chạy một bản (Firefox,
VS Code, Telegram) sẽ mở cửa sổ trong bản đang chạy trên desktop thật;
hộp thoại chọn file qua portal hiện trên desktop thật; người ngồi ở máy
không thấy app; phải tự lo clipboard, IME, khay.

## 3. Phần chung cho mọi desktop

- **Danh sách app:** đọc file `.desktop` (`Name`, `Exec`, `Icon`,
  `StartupWMClass`) thay cho Start Menu; `apps.json` vẫn như cũ, `path` là
  id file `.desktop` hoặc đường dẫn chương trình.
- **Khởi chạy:** `gio launch` / chạy `Exec` với môi trường của phiên
  (`WAYLAND_DISPLAY`, `DISPLAY`, `XDG_*`).
- **Cửa sổ thuộc app nào:** theo app_id Wayland / `desktopFileName` /
  `WM_CLASS`, không chỉ theo PID, vì app chạy một bản mở cửa sổ trong tiến
  trình có sẵn.
- **App XWayland trên Plasma/GNOME:** đi chung đường của compositor (KWin và
  Mutter quản lý cả cửa sổ XWayland), không cần nhánh X11.
- **Server/client:** bỏ chặn "chỉ host Windows" ở danh sách app.
- **Khoá màn hình:** báo cho người xem, như màn hình UAC/secure desktop bên
  Windows.

## 3a. Đã làm trên KDE Wayland và những điều học được (2026-12-13)

- **Đã chạy:** danh sách app từ `.desktop`, mở app, cửa sổ app thành cửa
  sổ riêng ở client-qml, kích thước stream theo cửa sổ, kéo/resize theo
  `window_hit` (thanh tiêu đề KWin giữ lại trong stream), hộp thoại của app
  thành cửa sổ riêng.
- **Hộp thoại chọn file của portal** (`xdg-desktop-portal-kde`) thuộc
  tiến trình portal và thường không có cửa sổ cha (app XWayland như
  Electron không đưa được handle cho portal): gán cho cửa sổ app active
  ngay trước khi nó hiện.
- **Phím:** logind (systemd ≥ 257) bắt Ctrl+Alt+Shift+Esc từ mọi bàn phím,
  cả bàn phím ảo, làm phím chú ý bảo mật → SDDM mở màn hình đăng nhập mới ở
  tty1, phiên KDE thành không active, agent mất quyền GPU. Agent không gửi
  tổ hợp này và Ctrl+Alt+F1..F12 lên host Linux.
- **Màn hình khoá:** stream cửa sổ của KWin vẫn có hình app khi màn hình
  khoá; agent không gửi hình nữa và bảo client mở phiên toàn màn hình để
  mở khoá.
- **Rò fd:** mỗi lần dựng lại importer EGL (mỗi lần cửa sổ đổi kích thước)
  từng để lại một fd render node; đã sửa trong lunaris-media.
- **Còn lại:** menu/popup chưa có; client Windows (D3D11VA AMD) đơ khi
  cửa sổ đổi kích thước giữa stream, chưa rõ nguyên nhân; `keep_on_screen`
  chưa làm trên KDE.

## 3b. Đã làm trên X11 (2026-12-14)

`lunaris-media/src/capture/linux_x11win.rs` (EWMH + XComposite + XShm) với
mặt tiền `linux_windows.rs`: phiên Wayland dùng KWin, còn lại dùng X11.

Những điều học được:

- Khung cắt phải tính tương đối với cửa sổ top-level (khung WM) trong mỗi
  lần chụp. Nếu dùng toạ độ trong danh sách cache, kích thước dao động
  597–600 px khi kéo cửa sổ, làm encoder dựng lại mỗi ~40 ms.
- `XShmSegmentInfo` phải nằm cố định (Box), vì `XShmCreateImage` giữ địa chỉ
  của nó. Bị di chuyển thì mọi `XShmGetImage` sau lần đổi kích thước đầu tiên
  đều lỗi (BadShmSeg): hình đứng hoặc đen sau khi phóng to/thu nhỏ.
- Hình giữ lại từ `start` chỉ dùng khi còn mới (< 250 ms).
- Màn hình khoá (Cinnamon: `org.cinnamon.ScreenSaver`) thì không gửi hình,
  có chủ đích. `busctl` phải có `--auto-start=no`.
- Kích thước stream của cửa sổ là bội của 16 (một macroblock).
- Khôi phục cửa sổ đang phóng to rồi đổi kích thước: kwin_x11 đo khung theo
  kiểu phóng to không viền (lệch 8x4 px), nên lệnh đổi kích thước chờ tới khi
  cửa sổ hết phóng to (tối đa 600 ms). Agent luôn gửi kích thước khi khôi
  phục, kể cả khi bằng kích thước phóng to (Firefox quay về kích thước cũ).
- App chạy qua trình thông dịch (blueman-manager trên python3) được nhận
  ra qua script trong cmdline.

Test case (`lunaris-media/scripts/test-x11-windows.sh`: Xvfb + kwin_x11
riêng; hoặc `DISPLAY=:0 … cargo test --lib x11 -- --include-ignored
--test-threads=1` trên desktop thật, màn hình không khoá):

| # | Trường hợp | Kiểm tra |
|---|---|---|
| u | Hình học (khung WM, bóng GTK, viền X, ở mọi vị trí), id .desktop, phiên X11 | unit test |
| 1 | Liệt kê | tiêu đề, pid, class, khung bao quanh client, không phải dialog |
| 2 | App id | `_GTK_APPLICATION_ID`, `_BAMF_DESKTOP_FILE` |
| 3 | Hộp thoại | `parent` = cửa sổ chính (WM_TRANSIENT_FOR) |
| 4 | Dock, skip-taskbar | bị đánh dấu SKIP_TASKBAR hoặc không liệt kê |
| 5 | Kích hoạt | trạng thái ACTIVE chuyển qua lại |
| 6 | Hình đầu tiên | đúng kích thước cửa sổ, đúng màu |
| 7 | Bị cửa sổ khác che | vẫn chụp được nội dung của chính nó |
| 8 | Bóng GTK (CSD) | bị cắt bỏ, 4 góc đúng màu |
| 9 | Đổi kích thước | đúng kích thước yêu cầu, có reinit, hình theo kịp, stream chia hết cho 16 |
| 10 | Kéo cửa sổ 40 lần | kích thước hình không đổi, ánh xạ chuột theo cửa sổ |
| 11 | Phóng to rồi khôi phục | hình theo kích thước mới rồi kích thước cũ |
| 12 | Thu nhỏ | không lỗi, không hình; mở lại có hình đúng màu |
| 13 | Toàn màn hình | bật/tắt |
| 14 | Đóng | gửi WM_DELETE_WINDOW, cửa sổ tự quyết |
| 15 | Cửa sổ bị huỷ khi đang stream | SourceClosed |
| 16 | Cửa sổ mở/đóng liên tục khi đang liệt kê | không lỗi, cửa sổ chính còn |
| 17 | Đang phóng to, viewer khôi phục với một kích thước | đúng kích thước đó |
| 18 | Viewer đổi kích thước nhiều bước liên tiếp | kích thước cuối đúng |
| a | Script của trình thông dịch | `apps::scripts_of_interpreters` (agent) |

## 3c. Viewer client-qml khi cửa sổ đổi kích thước (2026-12-14)

Stream cửa sổ đổi độ phân giải mỗi lần cửa sổ đổi kích thước; stream màn
hình thì không bao giờ. Đường D3D11VA của client-qml (port từ moonlight-qt,
vốn không gặp đổi độ phân giải) để FFmpeg dựng lại bề mặt giải mã giữa
stream trong khi renderer còn giữ hình cũ: sọc hồng, và driver AMD
(RX 6600 XT) bị reset (AMD_WATCHDOG, TDR), máy Windows đơ.

- Keyframe mang kích thước mới (đọc bằng parser FFmpeg): client mở decoder
  mới, theo đúng thứ tự giữa hai stream: giải phóng decoder cũ, tắt rồi bật
  renderer D3D11, rồi mới mở decoder mới. Dựng decoder mới khi cái cũ còn
  sống thì H.264 chạy được nhưng H.265 không ra hình.
- `window_state` có `maximized`: host phóng to/khôi phục (nút của chính app,
  trong stream) thì cửa sổ viewer phóng to/khôi phục theo; 1,5 s sau đó
  viewer không gửi kích thước ngược lại cho host.
- Encoder VAAPI (như AMF) chỉ mở lại cho bitrate mới khi đổi từ 1/5 trở lên,
  cách nhau ít nhất 2 s: trước đó mỗi bước ước lượng của viewer (1 s, +16
  kbps) mở lại encoder, mỗi giây một keyframe, hình mờ và mất gói trên WiFi.
- Client Windows mở từ link (không có console) ghi log vào
  `%LOCALAPPDATA%\Lunaris\client.log`.

Còn lại: sau vài lần đổi kích thước, đôi khi renderer D3D11 tự tắt ("no
decode session in get_format") và client vẽ qua CPU (hình vẫn đúng).

## 3d. Đã làm trên GNOME Wayland (2026-12-15)

GNOME Shell 50.1 / Mutter 18 (Ubuntu 26.04 trên laptop .69; phiên
gnome-shell headless riêng trên máy dev cho test).

- **Danh sách và thao tác:** extension `lunaris-windows@lunaris`
  (`agent/gnome-extension/`), D-Bus `org.lunaris.Windows` trên bus phiên:
  `List()` (JSON: id, tiêu đề, app id, pid, khung, buffer, trạng thái, cửa
  sổ cha), `SetState`, `Close`, `Resize`. Chỉ trả lời tiến trình có
  `/proc/<pid>/exe` tên bắt đầu bằng `lunaris` (như KWin chỉ cho
  `stream_window` với file `.desktop` cấp quyền). Dialog lấy app id của cửa
  sổ cha (cửa sổ gjs/Electron con không có app id riêng).
- **Video:** `org.gnome.Mutter.ScreenCast` riêng: `CreateSession` →
  `RecordWindow({window-id, cursor-mode 0})` → `Start` →
  `PipeWireStreamAdded` (`lunaris-media` `linux_gnome.rs`, một luồng tokio
  riêng vì zbus 6 không còn API chặn). Không hỏi gì.
- **Mutter vẽ cửa sổ vào buffer cỡ màn hình** và chỉ vùng của nó qua
  `SPA_META_VideoCrop` (vùng = buffer của cửa sổ, gồm cả bóng đổ GTK).
  `run_pipewire_loop` giờ đọc VideoCrop cho mọi stream; với cửa sổ GNOME
  (`set_cropped`) nó hỏi extension vị trí khung trong buffer mỗi khi vùng
  đổi cỡ (phóng to thì GTK bỏ bóng đổ) và chỉ gửi khung. DMA-BUF khi đó chỉ
  xin layout linear, nên cắt bằng cách dời offset, vẫn zero-copy.
- **Input:** chuột tuyệt đối qua uinput như KDE; bố cục màn hình của GNOME
  đọc từ `org.gnome.Mutter.DisplayConfig.GetCurrentState` (logical
  monitor, chia scale khi layout logical). Trước đó `desktop_layout` gọi
  `kscreen-doctor`, trong phiên GNOME lệnh này chờ KScreen không bao giờ
  trả lời: stream treo ở `map_input`.
- GNOME Shell làm tối cửa sổ cha khi có dialog modal, stream cũng tối theo
  (đúng như người ở máy host thấy).
- **Cài đặt:** gói agent đặt extension vào
  `/usr/share/gnome-shell/extensions/`; agent bật nó cho người dùng
  (`gnome-extensions enable`, hoặc thêm vào `enabled-extensions` khi Shell
  chưa biết nó). GNOME trên Wayland chỉ đọc extension mới khi đăng nhập:
  cài xong phải đăng xuất rồi đăng nhập lại một lần.
- **Test:** `lunaris-media/scripts/test-gnome-windows.sh <thư mục extension>`
  chạy gnome-shell headless trong D-Bus, Wayland socket, dconf riêng (không
  đụng desktop đang chạy) và 9 ca (`linux_gnome_live_tests.rs`): liệt kê,
  dialog, focus (bỏ qua khi headless không có seat), hình đầu đúng cỡ khung
  và màu, bị che, đổi cỡ, phóng to/khôi phục, thu nhỏ, đóng → SourceClosed.

## 4. Đề xuất thứ tự

1. **Thử nghiệm KWin** (phần video đã xong, xem 2.1; còn menu): một chương trình nhỏ xin
   `stream_window` với file `.desktop` cấp quyền, chụp vài khung bằng
   `gst-launch-1.0 pipewiresrc path=<node>`; kiểm tra cửa sổ bị che, thu
   nhỏ, và `stream_window` với UUID của một menu. Kết quả quyết định cách
   làm popup cho cả ba desktop.
2. **KDE Wayland** (máy dev): script KWin + `stream_window` + input, dùng
   lại `run_pipewire_loop`.
3. **X11** (laptop .69): XComposite, XTest.
4. **GNOME:** extension + Mutter ScreenCast/RemoteDesktop; tốn công nhất
   vì phải phát hành và cài extension.
5. wlroots/Hyprland: khi có người cần.

## Nguồn

- KDE bug 448294 "Screencasting a window on Wayland doesn't include
  subwindows": https://bugs.kde.org/show_bug.cgi?id=448294
- KDE bug 469793 (Spectacle ghi cửa sổ thiếu menu):
  https://bugs.kde.org/show_bug.cgi?id=469793
- Giao thức zkde screencast:
  https://wayland.app/protocols/kde-zkde-screencast-unstable-v1
- Mutter ScreenCast API:
  https://sources.debian.org/src/mutter/49.4-1/data/dbus-interfaces/org.gnome.Mutter.ScreenCast.xml
- Mutter RemoteDesktop API:
  https://sources.debian.org/src/mutter/49.4-1/data/dbus-interfaces/org.gnome.Mutter.RemoteDesktop.xml
- Mutter: popup khi screencast cửa sổ: https://gitlab.gnome.org/GNOME/mutter/issues/795
- ext-image-copy-capture: https://wayland.app/protocols/ext-image-copy-capture-v1
- Hyprland toplevel export: https://wayland.app/protocols/hyprland-toplevel-export-v1
- docs/app-windows-openuu-study.md (OpenUU: X11 XComposite, GNOME extension)
