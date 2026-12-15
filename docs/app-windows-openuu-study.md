# Nghiên cứu: OpenUU stream từng cửa sổ ứng dụng (Single-App Window) như thế nào

Nguồn: `/mnt/nvme/projects/OpenUU` (MIT), commit `071426b` (sau release v0.11.0). Chỉ đọc, không build.
Tài liệu này mô tả bằng lời và sơ đồ để Lunaris tự thiết kế; không chép code của OpenUU.

Quy ước đánh dấu:

- **[KC]**: đã kiểm chứng trong code OpenUU (có đường dẫn file và tên hàm/kiểu).
- **[SL]**: suy luận của người viết (từ code hoặc từ hiểu biết chung về Windows), chưa chạy thử.

Đường dẫn viết tắt:

- `win/` = `apps/windows/OpenUUApp/`
- `native/` = `apps/windows/native/`
- `mac/` = `apps/macos/Sources/OpenUUApp/`
- `linux/` = `crates/openuu-linux/src/`
- `core/` = `crates/openuu-core/src/`

---

## 0. Tóm tắt nhanh

| Chủ đề | OpenUU (host Windows) | Lunaris hiện tại |
|---|---|---|
| Cách capture một cửa sổ | `PrintWindow(hwnd, PW_RENDERFULLCONTENT)` trên GDI, CPU, mỗi cửa sổ một vòng lặp riêng | WGC qua helper chạy bằng token của user, ring 3 texture D3D11 dùng chung |
| Tiến trình host khi chạy dịch vụ | Dịch vụ ở session 0 khởi chạy `OpenUU.exe --service-host` trong session của console với **token SYSTEM đã đổi session id**; mọi thứ (capture, input) chạy trong tiến trình đó | Agent SYSTEM + helper user cho WGC |
| Popup/menu/dialog | Mỗi cửa sổ (chính, phụ, menu) có **stream video riêng** (một QUIC uni stream cho mỗi `window_id`), không giới hạn số slot | 3 slot track video phụ trong cùng phiên |
| Theo dõi cửa sổ | Poll `EnumWindows` mỗi 650 ms + "fast sync" 110 ms sau mỗi lần có input | Poll 100 ms (window_state) / 250 ms (popups) |
| Topology gửi về client | `WindowTopologyUpdate`: id, parent, kind (MAIN/POPUP/MENU), vị trí tương đối với parent, kích thước logic, title, icon | `window_state` JSON: title, fullscreen, monitor, slots |
| Client | Mỗi cửa sổ một cửa sổ OS thật (WPF / NSWindow / GTK4); menu là cửa sổ topmost không nhận focus | Mỗi slot một cửa sổ QML |
| UAC / secure desktop ở chế độ từng cửa sổ | **Không hiển thị**; input bị chặn, người dùng phải chuyển sang Full Desktop | Vừa thêm crop vùng DXGI |
| Game / fullscreen độc quyền | Không có xử lý riêng | Đang là vấn đề |

Kết luận ngắn: điểm đáng học nhất của OpenUU cho các vấn đề của Lunaris là (1) dùng `PrintWindow(PW_RENDERFULLCONTENT)` như một **đường dự phòng** cho cửa sổ Chromium/DirectComposition mà WGC chỉ trả khung đầu hoặc khung đen, (2) cơ chế "giữ khung cuối và mã hoá lại thành IDR khi được yêu cầu" + "chụp màn hình một lần nếu stream chưa ra khung nào", (3) mô hình một stream cho mỗi cửa sổ với `window_id` trong header, (4) cơ chế "suppress" khi người xem đóng proxy window mà không đóng app, (5) tạo proxy window **khi khung hình đầu tiên đến**, không phải khi topology đến.

---

## 1. Kiến trúc

### 1.1 Thành phần

```text
                        +---------------------------+
                        | openuu-coord (axum, Rust) |   đăng ký thiết bị, mã 9 số,
                        | crates/openuu-coord       |   tín hiệu / relay
                        +-------------+-------------+
                                      |
   Controller (client)                |                    Host
 +-----------------------+    QUIC (quinn / iroh)    +-----------------------------+
 | Windows: WPF          |<=========================>| Windows: WPF app hoặc       |
 |   win/Client/*        |  stream 0: ControlEnvelope|   --service-host (SYSTEM)   |
 | macOS: AppKit         |  uni stream / window_id:  |   win/Host/*                |
 | Linux: GTK4+GStreamer |    video Annex-B          | macOS: ScreenCaptureKit     |
 | Web: WebRTC/WebCodecs |  uni stream: audio, blob  | Linux: X11 XComposite /     |
 | iOS/Android/Harmony   |                           |   GNOME Wayland + extension |
 +-----------------------+                           | Android: chế độ Multi-Window|
            \                                        +-----------------------------+
             \__ lõi mạng chung: crates/openuu-core (Rust), gọi từ C# qua FFI
                 (win/Shared/OpenUUBridge.cs bọc OpenUURuntime*)
```

- Lõi mạng và giao thức nằm ở `core/` (Rust): `protocol.rs` (header video 23 byte), `transport.rs` (QUIC, gửi video theo từng cửa sổ, xử lý nghẽn), `webrtc_p2p.rs` (nâng cấp P2P cho web client). **[KC]**
- Ứng dụng Windows là C#/WPF + một DLL C++ `native/openuu_win_media.cpp` (capture GDI/DXGI, encoder/decoder Media Foundation, WASAPI). **[KC]**
- Ứng dụng Linux là Rust thuần (`crates/openuu-linux`), macOS là Swift. **[KC]**
- Giao thức điều khiển: `proto/openuu.proto`, message `ControlEnvelope` trên QUIC stream 0 (có độ dài u32 BE đứng trước). **[KC]**

### 1.2 Nền tảng nào hỗ trợ từng cửa sổ (host)

Theo `README.md` (mục "Single-App Window Mode", bảng "Platforms and Download") và code:

| Host | Từng cửa sổ | Cách capture | Nguồn |
|---|---|---|---|
| Windows 10/11 | Có | `PrintWindow(PW_RENDERFULLCONTENT)` mỗi HWND; Full Desktop dùng DXGI Desktop Duplication + GDI dự phòng | `win/Host/ScreenCaptureEngine.cs`, `native/openuu_win_media.cpp` `openuu_capture_hwnd_bgra` **[KC]** |
| macOS 14+ | Có | ScreenCaptureKit, `SCContentFilter(desktopIndependentWindow:)`, một `SCStream` cho mỗi cửa sổ | `mac/Host/ScreenCaptureEngine.swift` **[KC]** |
| Linux X11 | Có | `XCompositeRedirectWindow(Automatic)` + `XCompositeNameWindowPixmap`, dự phòng `XGetImage` | `linux/host/x11_backend.rs` (doc đầu file, `capture_window`) **[KC]** |
| Linux GNOME Wayland | Có (cần GNOME Shell extension đi kèm) | Mutter ScreenCast / PipeWire theo từng cửa sổ, dự phòng portal + `videocrop`; liệt kê cửa sổ qua D-Bus `org.openuu.GnomeBridge` | `linux/host/wayland_gnome.rs`, `apps/linux/gnome-extension/` **[KC]** |
| Wayland khác (KDE, wlroots) | Không thấy hỗ trợ từng cửa sổ | Chỉ portal toàn màn hình | `linux/host/wayland_portal.rs` **[SL]** từ việc chỉ có backend GNOME cho single-window |

### 1.3 Phiên làm việc bắt đầu thế nào, app được liệt kê và khởi chạy ra sao

```text
Client                                   Host (Windows)
  | Hello / HelloAck (PIN, khoá Ed25519)   |
  |--------------------------------------->|
  | ListAppsRequest{include_installed}     |
  |--------------------------------------->| WindowCatalog.BuildHostAppSummaries
  |<---------------------------------------| ListAppsResponse{AppInfo[]: bundle_id, name, pid,
  |                                        |   icon PNG b64, windows[]: AppWindowBrief, mru_rank...}
  | StartSessionRequest{bundle_id, window_id=0 hoặc HWND}
  |--------------------------------------->| MultiWindowCaptureManager.AddSharedApp
  |                                        |   / FocusAndShareSpecificWindow
  |<====== WindowTopologyUpdate ===========| PublishTopology
  |<====== video uni stream (window A) ====| ScreenCaptureEngine (mỗi cửa sổ một cái)
  |<====== video uni stream (menu B) ======|
```

- **Danh sách app** gồm app đang chạy (gom cửa sổ theo "app id" suy ra từ tiến trình) và, nếu `include_installed`, app cài trong Start Menu (quét `.lnk`, có cache) — `win/Host/WindowCatalog.cs` `BuildHostAppSummaries`, `GetCachedInstalledStartMenuApps`, `TryExtractExePathFromLnk`. **[KC]**
- **App id**: suy ra từ exe của tiến trình; có logic riêng cho runtime chung (`electron`, `javaw`, `pythonw`, `autohotkey`…) để tìm tên/biểu tượng thật từ `package.json`/`electron-builder` — `ResolveProcessMetadata`, `ResolveHostedAppMetadata`. App cài nhưng chưa chạy có id dạng `exe:<đường dẫn>`. **[KC]**
- **Khởi chạy** (`AddSharedApp` với id `exe:`): `Process.Start` (ShellExecute), rồi thử lại tối đa 25 lần cách 160 ms để tìm cửa sổ có cùng đường dẫn exe hoặc cùng PID, rồi đổi sang app id thật. **[KC]**
- Lệnh vòng đời app: `AppActionRequest` (`LAUNCH_OR_ACTIVATE`, `NEW_WINDOW`, `CLOSE_WINDOW`, `QUIT_APP`, `FORCE_QUIT_APP`) — `WindowCatalog.ExecuteAppAction`. **[KC]**
- "Full Desktop" là một app giả có id `__openuu_full_desktop__` và window id cố định `0x7FFFFF00` (`MultiWindowCaptureManager.FullDesktopBundleId/FullDesktopWindowId`). Chuyển giữa từng cửa sổ và toàn màn hình chỉ là mở app khác. **[KC]**

### 1.4 Mô hình tiến trình trên Windows (session 0)

```text
Session 0                                   Session của console (vd. 1)
+-------------------------------+           +----------------------------------------+
| OpenUUService (LocalSystem)   |  Create   | OpenUU.exe --service-host (token SYSTEM,|
|  OpenUUWindowsService.cs      |  Process  |   TokenSessionId = session console,     |
|  - theo WTSGetActiveConsole-  |  AsUser   |   lpDesktop = winsta0\default)          |
|    SessionId + SESSIONCHANGE  |---------->|  ServiceHostWorker.cs:                  |
|  - SendSAS khi được yêu cầu   |           |   OpenUUBridge (host), MultiWindow-     |
|  - circuit breaker khi con    |           |   CaptureManager, InputInjector, ...    |
|    chết liên tục              |           |  Named pipe ACL cho GUI của user        |
+-------------------------------+           +----------------------------------------+
```

- Dịch vụ nhân bản **token của chính nó (SYSTEM)**, đặt `TokenSessionId` sang session console rồi `CreateProcessAsUserW` vào `winsta0\default` — `win/Service/OpenUUWindowsService.cs` `LaunchHostWorkerInSession`. **[KC]**
- Vì không dùng WGC, OpenUU **không gặp** vấn đề "WGC từ chối SYSTEM" mà Lunaris gặp (xem `lunaris-media-uac/src/capture/wgc_helper.rs` đầu file). `PrintWindow` và `SendInput` hoạt động được từ một tiến trình SYSTEM nằm trong session của user. **[KC]** cho việc không dùng WGC; **[SL]** cho việc PrintWindow chạy ổn dưới SYSTEM (code giả định như vậy, README mô tả dịch vụ là đường chính thức).
- Luồng input và DXGI tự `OpenInputDesktop` + `SetThreadDesktop` để theo desktop đang nhận input (Default ↔ Winlogon) — `native/openuu_win_media.cpp` `sync_current_thread_to_input_desktop_impl`, `win/Host/InputInjector.cs` `EnsureInputThreadSyncedToDesktop`. **[KC]**
- Chế độ không có dịch vụ: app WPF chạy bằng quyền user; nếu cửa sổ đích là tiến trình elevated thì input bị UIPI chặn và host báo người dùng "Elevate" — `InputInjector.ProcessControlEvent`, `WarnUipiBlocked`, `Win32Interop.IsProcessElevated`. **[KC]**
- Điểm yếu: khi chạy `--service-host` (SYSTEM), `AddSharedApp` / `ExecuteAppAction(NEW_WINDOW)` gọi `Process.Start` bình thường, không thấy chỗ nào lấy token user (`WTSQueryUserToken`) để khởi chạy app. **[KC]** cho việc không có; **[SL]** hệ quả là app mở từ client sẽ chạy dưới SYSTEM. Lunaris nên tránh lỗi này (Lunaris đã có cơ chế chạy helper bằng token user).

---

## 2. Phát hiện và theo dõi cửa sổ trên host

### 2.1 Bộ lọc cửa sổ (Windows)

Hai hàm liệt kê trong `win/Host/WindowCatalog.cs`, cả hai dùng `EnumWindows` (thứ tự trước-ra-sau theo z-order):

**`FetchNormalWindows`** (dùng cho danh sách app):

1. Bỏ nếu không `IsWindowVisible` hoặc bị cloak (`DwmGetWindowAttribute(DWMWA_CLOAKED)`, `Win32Interop.IsWindowCloaked`) — loại cửa sổ UWP bị treo và cửa sổ ở desktop ảo khác.
2. Bỏ PID 0 và PID của chính OpenUU.
3. Bỏ `WS_CHILD`; bỏ tool window (`WS_EX_TOOLWINDOW` mà không có `WS_EX_APPWINDOW`).
4. Bỏ theo tên lớp: `Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`, `Windows.UI.Core.CoreWindow`, `MultitaskingViewFrame`, `XamlExplorerHostIslandWindow`, `ForegroundStaging`, `tooltips_class32`, `SysShadow`, `SysDragImage`, `IME`, `MSCTFIME UI` (danh sách `IgnoredClasses`). `ApplicationFrameWindow` (khung UWP) được giữ, và PID thật lấy từ `CoreWindow` con (`Win32Interop.ResolveEffectiveWindowPid`).
5. Bỏ cửa sổ không có tiêu đề.
6. Bỏ cửa sổ nhỏ hơn 120×90 điểm logic (trừ khi đang minimize; khi minimize thì dùng kích thước giả 960×640).
**[KC]**

**`FetchTrackedWindows`** (dùng khi đang stream, chỉ cho các app đang chia sẻ):

1. Bỏ cửa sổ ẩn, **đang minimize**, bị cloak; bỏ lớp `SysShadow`, `SysDragImage`, `IME`, `MSCTFIME UI`.
2. Chỉ giữ cửa sổ có app id thuộc tập đang chia sẻ **hoặc** PID nằm trong cây tiến trình con của các PID đang chia sẻ (`Win32Interop.ExpandDescendantPids`: chụp Toolhelp32, đi ngược cha tối đa 8 cấp).
3. Bỏ `WS_CHILD`.
4. Phân loại **menu/popup** nếu: lớp `#32768` (menu Win32), hoặc có `WS_POPUP` và (có `WS_EX_TOOLWINDOW`/`WS_EX_NOACTIVATE` hoặc là "popup gọn không tiêu đề": không tiêu đề, không `WS_EX_APPWINDOW`, nhỏ hơn 420×460 điểm).
5. Ngưỡng kích thước: menu/popup phải ≥ 52×28 và (≥ 68 rộng hoặc ≥ 48 cao) — khớp với hàm `isCapturablePopoverFrame` bên macOS. Cửa sổ thường phải ≥ 130×100, và nếu không tiêu đề + tool window thì bỏ.
6. Ghi lại `ZOrderIndex` theo thứ tự `EnumWindows`, kích thước vật lý theo `DWMWA_EXTENDED_FRAME_BOUNDS` (bỏ viền bóng), và hệ số DPI.
**[KC]**

Ghi chú: tooltip lớp `tooltips_class32` chỉ bị loại ở `FetchNormalWindows`; ở `FetchTrackedWindows` nó có thể lọt vào như popup nếu đủ lớn. **[KC]** cho danh sách lớp; **[SL]** cho hệ quả.

### 2.2 Cửa sổ chính, cửa sổ phụ, menu

Trong `win/Host/MultiWindowCaptureManager.cs`:

- Mỗi app có một **cửa sổ chính** (`_primaryWindowByApp`), chọn bằng `PickPreferredPrimaryWindow`: ưu tiên tiêu đề trùng tên app, rồi tiêu đề bắt đầu bằng tên app, rồi diện tích lớn nhất. Nếu cửa sổ chính đóng thì chọn lại theo cùng quy tắc. **[KC]**
- Khi phát topology (`PublishTopology`):
  - cửa sổ chính: `kind = 0` (MAIN), `parent = 0`;
  - cửa sổ thường khác của app: `kind = 1`, `parent =` cửa sổ chính;
  - menu/popup: `kind = 2`, `parent =` cửa sổ thường cùng PID/app **giao nhau nhiều nhất** về diện tích (`OverlapArea`), không có thì cửa sổ chính;
  - `rel_x/rel_y` = vị trí logic của cửa sổ trừ vị trí logic của parent.
  **[KC]**
- Lưu ý: trên Windows, trường `z_order` và `scale_factor` của `WindowInfo` **không được điền**; danh sách được sắp theo `window_id` trước khi gửi. Client không biết thứ tự xếp chồng thật trên host. **[KC]** (model `win/Shared/OpenUUModels.cs` `WindowTopologyItem` không có các trường này).
- Trên Linux X11, `dialog` được gắn parent qua `WM_TRANSIENT_FOR`, popup là các cửa sổ `override_redirect` con của root; `_NET_WM_WINDOW_TYPE` (MENU, DROPDOWN_MENU, POPUP_MENU, TOOLTIP, COMBO, DIALOG, UTILITY) dùng để phân loại — `linux/host/x11_backend.rs` `list_windows`, `inspect_managed_window`, `inspect_override_redirect_popup`. **[KC]**

### 2.3 Poll hay sự kiện

- **Windows: chỉ poll, không có WinEvent hook.** `DispatcherTimer` 650 ms gọi `SyncAppWindows` (`EnsurePolling`). Sau mỗi input "thật" vào cửa sổ thường (mouse down/up/drag, scroll, phím, text), `InputInjector.OnNormalWindowInteracted` → `NotifyWindowInteracted` hẹn một lần đồng bộ sau **110 ms** (có huỷ/gộp). Đây là cách họ bắt menu vừa mở sau click mà không cần hook. **[KC]** (không tìm thấy `SetWinEventHook` trong `apps/windows`).
- **macOS**: vòng poll 750 ms (`MultiWindowCaptureManager.swift`, `pollTask`) kết hợp Accessibility (`kAXWindows`, `kAXFocusedWindow`) và `CGWindowListCopyWindowInfo`. **[KC]**
- **Linux X11**: liệt kê cửa sổ **mỗi tick khung hình** trong `x11_and_topology_worker_loop` (`linux/host/manager.rs`), topology chỉ gửi khi đổi (`publish_topology_if_changed`). **[KC]**
- Topology chỉ phát khi khác lần trước (so sánh toàn bộ danh sách) hoặc khi `force` — `PublishTopology`. **[KC]**

### 2.4 Cửa sổ mới / đóng / focus

Trong mỗi lần `SyncAppWindows` **[KC]**:

1. Nếu cửa sổ foreground đang minimize và thuộc cây PID đang chia sẻ → `ShowWindow(SW_RESTORE)` (trường hợp người dùng bấm vào một cửa sổ con đã thu nhỏ, ví dụ trình xem ảnh của WeChat).
2. Lấy danh sách `FetchTrackedWindows`, thêm PID mới vào tập theo dõi.
3. Xử lý danh sách **suppressed** (xem 5.4).
4. Cửa sổ biến mất → dispose engine capture của nó.
5. Cửa sổ mới → tạo `ScreenCaptureEngine` mới; cửa sổ cũ → cập nhật kích thước logic/vật lý cho engine.
6. Phát topology; nếu `forcePublish` thì yêu cầu keyframe trên mọi engine.

Focus không được theo dõi như trạng thái riêng: host chỉ kích hoạt cửa sổ khi có input (xem 5.3). `FocusWindowRequest` có trong proto nhưng client/host Windows không dùng. **[KC]** (không có handler `focus_window` trong `win/App/AppState.cs` / `win/Service/ServiceHostWorker.cs`).

---

## 3. Capture

### 3.1 Windows: một vòng lặp cho mỗi cửa sổ

```text
 ScreenCaptureEngine (mỗi HWND, Task LongRunning)
 ┌──────────────────────────────────────────────────────────────────┐
 │ loop:                                                            │
 │   nếu bị pause (mobile) -> ngủ 35 ms                             │
 │   nếu HWND chết -> thoát                                         │
 │   nếu không minimize: đọc lại bounds (DWM extended frame) + DPI  │
 │      đổi > 2 px -> yêu cầu dựng lại encoder                      │
 │   tính fps/độ phân giải/bitrate theo mạng (LAN/WAN/relay), RTT,  │
 │      mức nghẽn, lựa chọn chất lượng của client                   │
 │   nếu cần: huỷ + tạo encoder Media Foundation mới (H.264/HEVC)   │
 │   openuu_capture_hwnd_bgra(hwnd, encW, encH) -> BGRA + hash      │
 │   quyết định có mã hoá không (xem 3.4)                           │
 │   encode -> OnEncodedFrame(codec, flags, window_id, pts,         │
 │                             reportedW, reportedH, AnnexB)        │
 │   ngủ phần còn lại của 1000/fps ms                               │
 └──────────────────────────────────────────────────────────────────┘
```

Nguồn: `win/Host/ScreenCaptureEngine.cs` `CaptureLoop`, `ComputeDimensions`, `EffectiveFps`, `ComputeBitrate`. **[KC]**

Hàm capture native `openuu_capture_hwnd_bgra` (`native/openuu_win_media.cpp`) làm các bước sau **[KC]**:

1. Trả 0 ("không có khung") nếu HWND không hợp lệ hoặc **đang minimize**.
2. Lấy `GetWindowRect` và `DWMWA_EXTENDED_FRAME_BOUNDS` để tính vùng crop bỏ viền bóng trong suốt của Win10/11.
3. **Thăm dò treo**: gửi `WM_NULL` bằng `SendMessageTimeoutW` với `SMTO_ABORTIFHUNG`, timeout 35 ms. Lý do: `PrintWindow` gửi message đồng bộ tới luồng UI của app, app treo sẽ làm treo capture.
4. Nếu app phản hồi: `PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT)` vào bitmap kích thước toàn cửa sổ.
5. Nếu app không phản hồi hoặc PrintWindow lỗi: `BitBlt` từ DC màn hình tại vị trí cửa sổ (`SRCCOPY | CAPTUREBLT`) — chỉ đúng khi cửa sổ không bị che.
6. **Cửa sổ DPI-virtualized** (app không DPI-aware trên màn hình DPI cao): PrintWindow vẽ ở kích thước 96 DPI, nên vùng crop được nhân tỉ lệ `GetDpiForWindow / GetDpiForMonitor(MDT_EFFECTIVE_DPI)`.
7. Copy 1:1 bằng `BitBlt` sang DIB (cố ý không dùng `StretchBlt HALFTONE` vì làm mờ ClearType), rồi resample "area/bilinear" trên CPU về kích thước encoder, và tính hash FNV nhanh của khung.

Đặc điểm hệ quả **[SL]**:

- **Che khuất**: PrintWindow lấy nội dung từ chính cửa sổ (DWM redirection), nên cửa sổ bị che vẫn chụp đúng; chỉ đường dự phòng BitBlt bị ảnh hưởng.
- **Chromium/Electron/DirectComposition**: cờ `PW_RENDERFULLCONTENT` là cờ (Windows 8.1+) yêu cầu DWM dựng cả nội dung DirectComposition/GPU; đó là lý do OpenUU chụp được Chrome, Electron, WeChat mà không cần WGC. Code không có nhánh riêng cho Chromium. OpenUU hỗ trợ nhiều app Electron (có hẳn logic nhận diện `electron.exe`), điều này gợi ý đường này dùng được với app Chromium trong thực tế.
- **Chi phí**: toàn bộ là GDI + CPU (copy, resample, chuyển NV12), và gọi đồng bộ vào luồng UI của app ở mỗi khung. Ở 4K/60 fps hoặc với game, chi phí và độ giật sẽ cao hơn nhiều so với WGC/DXGI zero-copy.
- **Game / fullscreen độc quyền**: không có xử lý riêng. Game DirectX fullscreen độc quyền thường không vẽ qua DWM, nên PrintWindow dễ ra đen; trong `BuildHostAppSummaries`, "fullscreen" chỉ là `IsZoomed` (maximize). **[KC]** cho việc không có xử lý; **[SL]** cho hành vi với game.

### 3.2 macOS và Linux (để so sánh)

- **macOS**: mỗi cửa sổ một `SCStream` với `SCContentFilter(desktopIndependentWindow:)`, `minimumFrameInterval` theo fps, `queueDepth = 6` — `mac/Host/ScreenCaptureEngine.swift`. Hai mẹo đáng chú ý **[KC]**:
  - Sau khi bắt đầu stream, nếu sau **140, 450, 900 ms** vẫn chưa có khung nào được mã hoá, gọi `SCScreenshotManager.captureSampleBuffer` để chụp một ảnh và mã hoá thành khung đầu tiên (cửa sổ tĩnh hoặc ở Space khác không phát "damage").
  - Khi client yêu cầu keyframe (`requestKeyframeOnQueue`): **mã hoá lại buffer cuối cùng đã lưu thành IDR** ngay lập tức (cửa sổ/menu tĩnh không tạo khung mới); nếu chưa có buffer nào thì chụp ảnh một lần như trên.
- **Linux X11**: `XCompositeRedirectWindow(AUTOMATIC)` một lần cho mỗi cửa sổ, rồi `NameWindowPixmap` + `GetImage` mỗi khung (chụp được khi bị che); cắt `_GTK_FRAME_EXTENTS` (bóng client-side của GTK) và bù toạ độ click tương ứng; tự bỏ minimize khi bắt đầu chia sẻ — `linux/host/x11_backend.rs`. **[KC]**
- **GNOME Wayland**: extension GNOME Shell cung cấp danh sách cửa sổ, topology popup, resize, focus và đổi toạ độ input qua D-Bus; video lấy từ Mutter ScreenCast theo từng cửa sổ qua PipeWire, dự phòng portal + `videocrop` — `linux/host/wayland_gnome.rs`. **[KC]**

### 3.3 Minimize, resize, DPI, nhiều màn hình

- **Minimize**: khi bắt đầu chia sẻ một app, mọi cửa sổ minimize của app đó (kể cả cửa sổ không tiêu đề) được `SW_RESTORE` — `AddSharedApp`, `WindowCatalog.RestoreMinimizedAppWindows`, chú thích nói rõ lý do là "để PrintWindow có bề mặt DWM hoạt động". Khi đang stream mà người dùng ở host minimize, cửa sổ rơi khỏi `FetchTrackedWindows`, engine bị huỷ và proxy window trên client bị đóng (xem 5.1). Khi có input tới một cửa sổ minimize thì restore trước (`InputInjector.ActivateWindowForInput`). **[KC]**
- **Resize trên host**: engine đọc lại bounds mỗi khung, đổi > 2 px thì dựng lại encoder và bắt IDR. **[KC]**
- **DPI**: mọi kích thước trao đổi bằng **điểm logic** (pixel vật lý / hệ số DPI của cửa sổ). Header video mang `reportedW/H = logic × 2` (để giữ nửa điểm), client chia 2 — `ComputeDimensions`, `ProxyWindow.SyncRemoteFrameSize`. Độ phân giải mã hoá thì theo pixel vật lý, có giới hạn cạnh dài theo mạng (LAN 3200, WAN 1280–2560, relay 1280–1920) và theo lựa chọn chất lượng. **[KC]**
- **Nhiều màn hình**: không có xử lý riêng; vị trí trong topology là tương đối với parent nên không cần biết màn hình. Client giới hạn kích thước proxy vào work area của màn hình hiện tại trừ 40 điểm. **[KC]**

### 3.4 Nhịp khung (frame pacing)

Trong `CaptureLoop` **[KC]**:

- Ngủ cố định đến hết `1000 / fps` ms (tối thiểu 15 ms) bằng `WaitHandle.WaitOne`. Không có đồng bộ với DWM/vsync.
- **Bỏ khung không đổi** bằng hash của ảnh đã resample: không mã hoá nếu hash giống lần trước, trừ khi:
  - đang trong **14 khung "khởi động"** sau khi bắt đầu hoặc sau IDR (để decoder xả DPB ngay cả với cửa sổ tĩnh);
  - đã quá **250 ms** kể từ khung gửi cuối ("keep-fresh", khung P gần như rỗng);
  - sau một thay đổi, có một khung "tinh chỉnh" ở mốc **140 ms** (để chất lượng ảnh tĩnh sau khi cuộn được nâng lên).
- Fps hiệu dụng: LAN 20–60, WAN trực tiếp tối đa 30/45 tuỳ RTT/nghẽn, relay 18–30.
- Popup/menu luôn H.264 (không HEVC) và mã hoá tối thiểu 128 px để encoder phần cứng không lỗi với ảnh quá nhỏ.

Phía mạng (`core/transport.rs` `submit_video_frame_realtime` và vòng ghi video) **[KC]**:

- Mỗi `window_id` có **một QUIC unidirectional stream riêng**; byte đầu là `StreamType::Video`, rồi các khung với header 23 byte.
- Khi hàng đợi gửi đầy: bỏ các khung P của **cửa sổ đó** cho tới IDR kế tiếp, báo host tăng mức nghẽn (giảm bitrate/độ phân giải, bắt IDR; trên relay gộp IDR tối đa 1 lần / 3 s); khi IDR tới thì **reset stream cũ của cửa sổ đó và mở stream mới**, để dữ liệu cũ đang kẹt không chặn khung mới.
- Mức nghẽn tự giảm một bậc sau 8 s (relay 10 s) không nghẽn.

Phía client Windows: mỗi cửa sổ có một decoder Media Foundation chạy trên luồng nền, xuất ra `WriteableBitmap` của WPF; có "chế độ jitter WAN" — `win/Client/VideoDisplayRenderer.cs` (`FastVideoRouter`, `VideoDisplayRenderer`). **[KC]** Không thấy bộ đệm phát theo PTS phức tạp. **[SL]**

---

## 4. Giao thức

### 4.1 Message điều khiển (proto/openuu.proto)

| Nhóm | Message | Ý nghĩa với từng cửa sổ |
|---|---|---|
| Khám phá | `ListAppsRequest` / `ListAppsResponse{AppInfo}` | App đang chạy + app đã cài; mỗi app có `windows[]` (`AppWindowBrief`: id, title, minimized, fullscreen, location_hint) |
| Phiên | `StartSessionRequest{bundle_id, window_id, max_fps, codec}`, `StartSessionResponse{primary_window_id}`, `StopSessionRequest{window_id}` | Bắt đầu chia sẻ app (hoặc một cửa sổ cụ thể); dừng một cửa sổ |
| Topology | `WindowTopologyUpdate{WindowInfo[]}` | `window_id`, `parent_window_id`, `kind` (MAIN/POPUP/MENU), `rel_x/rel_y` (so với parent), `width/height` (logic), `scale_factor`, `title`, `z_order`, `icon_png_b64` |
| Điều khiển cửa sổ | `ResizeWindowRequest{window_id, w, h}`, `FocusWindowRequest`, `RequestKeyframe{window_id}`, `AppActionRequest` | Resize theo điểm logic; keyframe theo cửa sổ |
| Input | `MouseEvent`, `ScrollEvent`, `KeyEvent`, `TextCommitEvent` | Đều có `window_id`; toạ độ là **điểm logic so với góc trên-trái cửa sổ** |
| Con trỏ | `CursorUpdate{kind, png_data, hotspot}` | Kiểu con trỏ dạng chuỗi ("arrow", "ibeam", …) |
| Khác | `NotificationEvent`, `BadgeUpdate` theo `app_bundle_id`; `FileDropAction{window_id, x, y}` | Badge chưa đọc trên taskbar/Dock |

**[KC]** toàn bộ bảng.

- Window id trên Windows **chính là HWND** ép kiểu u32 (`ShareableWindowItem.WindowId`); host dựng lại HWND từ id khi nhận input (`InputInjector.ResolveHwnd`). **[KC]**
- Mã phím trên dây là **macOS CGKeyCode** cho mọi nền tảng; host Windows dịch sang VK (`KeyCodeMapper.TryMapCgKeyCodeToVk`). **[KC]**

### 4.2 Header video (core/protocol.rs)

```text
[StreamType=0x01] (1 lần đầu stream)
lặp lại: codec(1) flags(1) reserved(1) window_id(4) timestamp_us(8) width(2) height(2) payload_len(4) | Annex-B
```

`flags` bit 0 = keyframe; `width/height` là kích thước logic × 2 của cửa sổ (không phải kích thước mã hoá). **[KC]** (`VIDEO_HEADER_LEN = 23`, `VideoFrame::encode_frame`).

Ý nghĩa thiết kế: client biết kích thước logic **cùng lúc với khung hình**, nên tự đổi kích thước proxy đúng lúc khung mới tới, không phải chờ topology (vốn đến chậm hơn, mỗi 650 ms). **[SL]**

### 4.3 Encoder theo cửa sổ

Mỗi cửa sổ có encoder riêng (Media Foundation MFT phần cứng, H.264 hoặc HEVC), dựng lại khi kích thước/fps/bitrate đổi. Không ghép nhiều cửa sổ vào một khung. **[KC]** (`openuu_encoder_create` trong `CaptureLoop`).

---

## 5. Client

### 5.1 Tạo và đồng bộ proxy window (Windows client)

Nguồn: `win/Client/RemotePeerSession.cs`, `win/Client/ProxyWindow.xaml.cs`.

```text
 khung video (window_id W) ──► FastVideoRouter.RouteAndEnqueue
                                  │ lần đầu thấy W hoặc kích thước đổi
                                  ▼
                       EnsureProxyWindow(W)  ◄── nếu W nằm trong _locallyClosedWindows: bỏ qua
                         - vị trí ban đầu: nếu có parent -> parent.Left/Top + rel
                                           nếu không -> so le theo số cửa sổ
                         - AppUserModelID riêng: "ren.onekb.openuu.proxy.<phiên>.<app>.<W>"
                         - icon app ghép huy hiệu OpenUU
                       SyncRemoteFrameSize(W, reportedW, reportedH)
                         - lần đầu: đặt kích thước = kích thước logic (giới hạn work area) rồi Show()

 WindowTopologyUpdate ──► ReconcileRemoteWindows
                         - cập nhật title/icon/kind cho proxy có sẵn
                         - proxy không còn trong topology -> đóng (CloseProgrammatically)
                         - kind=2 -> ConfigureFloatingPopover + đặt vị trí theo parent
```

**[KC]** các bước trên. Điểm quan trọng: **proxy window được tạo khi khung video đầu tiên tới**, không phải khi topology tới (`Bridge.OnVideoFrame` → `EnsureProxyWindow`). Nhờ vậy không có cửa sổ trống/đen chờ hình. **[KC]**

Các thuộc tính đồng bộ:

| Thuộc tính | Cách làm | Nguồn |
|---|---|---|
| Vị trí cửa sổ chính | **Không đồng bộ** với vị trí trên host; client tự đặt, người dùng tự kéo | `EnsureProxyWindow` **[KC]** |
| Vị trí menu/popup (`kind=2`) | parent.Left/Top + `rel_x/rel_y` × (kích thước proxy parent / kích thước logic từ xa); cập nhật lại khi parent di chuyển (`OnWindowMovedByUser` → `RefreshFloatingPopoversPlacement`) | `ApplyTopologyToProxyWindow`, `UpdatePopoverPlacement` **[KC]** |
| Kích thước | Theo kích thước logic trong header video; nếu người dùng vừa resize (< 750 ms) thì không ghi đè | `SyncRemoteFrameSize` **[KC]** |
| Resize từ client | Chỉ khi người dùng kéo viền (`WM_SYSCOMMAND SC_SIZE` / `WM_SIZING`), gửi **một lần ở `WM_EXITSIZEMOVE`**; bỏ qua khi đổi DPI (`WM_DPICHANGED`, chặn 600 ms), khi di chuyển, khi maximize/minimize, khi đặt kích thước bằng code | `WndProc`, `OnWindowSizeChanged` **[KC]** |
| Maximize | Maximize proxy chỉ **phóng to cục bộ** (không gửi resize vì không ở trạng thái Normal); host cũng bỏ qua resize khi cửa sổ host đang `IsZoomed` | `OnWindowSizeChanged`, `InputInjector` nhánh `resize_window` **[KC]** |
| Minimize | Chỉ cục bộ; không báo host | **[KC]** (không có message) |
| Taskbar | Mỗi cửa sổ thường một nút taskbar riêng (AppUserModelID riêng), có badge chưa đọc; popup `ShowInTaskbar=false` | `OnSourceInitialized`, `UpdateTaskbarBadge` **[KC]** |
| Popup/menu | `Topmost`, không nhận focus (`ShowActivated=false`, `WS_EX_NOACTIVATE`, `WS_EX_TOOLWINDOW`), không resize, không khung; nếu có popup lớn hơn cùng parent thì popup nhỏ thành "overlay preview" xuyên chuột (`WS_EX_TRANSPARENT | WS_EX_LAYERED`) | `ConfigureFloatingPopover`, `ApplyExStylesForPopover` **[KC]** |
| Transient parent | **Không** dùng `Owner` của WPF cho popup; chỉ dùng Topmost + vị trí tương đối | **[KC]** (Owner chỉ dùng cho thanh tiêu đề tách rời) |
| Thanh tiêu đề | Proxy không có khung OS thông thường; có "pill" hiện khi rê lên mép trên (kéo để di chuyển, nút đóng từ xa / đóng stream), hoặc thanh tách rời | `HoverTitlebarPill_*`, `EnsureDetachedBarAttached` **[KC]** |

Linux client (GTK4, `linux/client/proxy_window.rs`): MAIN và POPUP độc lập là cửa sổ top-level; **menu/popup con được vẽ chồng bên trong cửa sổ cha bằng `gtk4::Fixed`** tại `(rel_x, rel_y)` có scale, kèm hit-test — chú thích nói rõ là để tránh việc Wayland không cho đặt vị trí cửa sổ toàn cục. **[KC]** Đây là điều đáng chú ý cho client Qt của Lunaris khi chạy trên Wayland.

macOS client: popup là NSWindow ở level `.floating` (hoặc `.popUpMenu` cho overlay preview), thanh tách rời là child window (`addChildWindow`) — `mac/Client/ProxyWindowController.swift`. **[KC]**

### 5.2 Đóng proxy window

```text
Người dùng đóng proxy W (nút X)
   -> client: thêm W (và các con có parent=W) vào _locallyClosedWindows,
              VideoRouter.Suppress(W), StopSessionRequest{W}
   -> host:   StopWindow(W): huỷ engine, đưa W vào _suppressedWindows
              (ghi lại vị trí, kích thước, tiêu đề, số thứ tự tương tác)
              nếu app không còn cửa sổ thường nào được chia sẻ -> bỏ app khỏi danh sách chia sẻ
   App trên host KHÔNG bị đóng.

W được bỏ suppress khi:
   - kích thước/vị trí đổi > 3 điểm, hoặc tiêu đề đổi, hoặc
   - sau một tương tác mới, W thành foreground, hoặc
   - W từng nằm sau cửa sổ đang hoạt động rồi lại lên trước nó trong z-order
   - W biến mất (được dọn khỏi danh sách)
```

**[KC]** — `RemotePeerSession` (`OnWindowClosedByUser`), `MultiWindowCaptureManager.StopWindow`, đoạn xử lý `_suppressedWindows` trong `SyncAppWindows`.

Muốn đóng thật thì dùng nút "Close remote" / `Cmd+W` (host gửi `WM_CLOSE` tới HWND — `InputInjector.HandleKeyEvent`) hoặc `AppActionRequest` `CLOSE_WINDOW` (`WM_CLOSE`), `QUIT_APP` (`CloseMainWindow`, không được thì `Kill`), `FORCE_QUIT_APP` (`Kill`); `explorer` không bao giờ bị kill. **[KC]**

### 5.3 Input

Client gửi toạ độ logic tương đối với cửa sổ. Trên host (`win/Host/InputInjector.cs`, một luồng worker có hàng đợi) **[KC]**:

1. Nếu id là Full Desktop → đường riêng.
2. Nếu desktop nhận input **không phải Default** (Winlogon/UAC) → **bỏ** mọi input từng cửa sổ (mouse down, phím, text, scroll) và cảnh báo "chuyển sang Full Desktop để mở khoá" (`WarnSecureDesktopSingleWindow`).
3. Đồng bộ luồng với input desktop; dựng HWND từ id; nếu không còn → bỏ.
4. Nếu không phải admin/SYSTEM và tiến trình đích elevated → bỏ + cảnh báo UIPI.
5. Toạ độ màn hình = bounds DWM của cửa sổ + toạ độ logic × DPI, **kẹp vào trong cửa sổ** (cách mép 1–2 px).
6. **Mouse down / phím / text**: kích hoạt cửa sổ trước (`ActivateWindowForInput`): restore nếu minimize; không kích hoạt nếu foreground hiện tại là menu/popup của cùng tiến trình (để không đóng menu đang mở); `AttachThreadInput` với luồng foreground → `BringWindowToTop` + `SetForegroundWindow`; nếu vẫn không lên được thì đặt TOPMOST rồi NOTOPMOST để đưa lên đầu z-order.
7. Gửi bằng `SendInput` toạ độ tuyệt đối (chuột) / VK (phím) / Unicode (text từ IME client).
8. **Hover move**: giới hạn 30 ms một lần; ở "silent mode" (mặc định) thì **không** di chuột thật cho cửa sổ thường khi chỉ rê, chỉ cho popup.
9. **Silent mode**: trước khi "nhảy" con trỏ thật để click, lưu vị trí con trỏ của host; sau khi nhả chuột 20–65 ms thì trả con trỏ về chỗ cũ (`SaveHostCursorBeforeWarp`, `ScheduleHostCursorRestore`), để người ngồi ở máy host ít bị phiền.

Hệ quả **[SL]**: vì input là `SendInput` lên toạ độ màn hình, cửa sổ đích **phải nằm trên cùng** ở vị trí click trên host. OpenUU giải quyết bằng cách đưa cửa sổ lên trước ở mỗi mouse down. Cửa sổ nằm ngoài màn hình hoặc bị một cửa sổ topmost khác che sẽ nhận click sai.

Phía client: router phím phân biệt phím tắt/điều khiển (gửi `KeyEvent` vật lý) với phím in được (qua IME, gửi `TextCommitEvent`), theo dõi cặp down/up để không gửi up mồ côi, và thả mọi phím đang giữ khi proxy mất focus (`ProxyWindow.Deactivated` → `ReleaseAllTrackedKeys`; Linux: `linux/client/key_router.rs`). **[KC]**

### 5.4 Con trỏ

Host Windows sau mỗi input gọi `GetCursorInfo`, so handle với bảng con trỏ hệ thống (`LoadCursor(IDC_*)`) để ra chuỗi kiểu ("arrow", "ibeam", "pointing_hand", "resize_lr", …), chỉ gửi `CursorUpdate` khi đổi — `InspectAndEmitCursor`, `BuildCursorMap`. Không gửi ảnh con trỏ tuỳ biến (dù proto có `png_data`). Client đặt con trỏ WPF tương ứng (`ProxyWindow.ApplyRemoteCursor`). Con trỏ không được vẽ vào video. **[KC]**

---

## 6. Các trường hợp đặc biệt

| Trường hợp | OpenUU xử lý | Nguồn / mức |
|---|---|---|
| **UAC / secure desktop** ở chế độ từng cửa sổ | Không hiện hộp UAC. Input từng cửa sổ bị bỏ khi input desktop không phải Default; người dùng phải mở Full Desktop. Ở Full Desktop với dịch vụ SYSTEM: DXGI được dựng lại trên desktop mới, một tick dự phòng GDI BitBlt để LogonUI/UAC hiện ngay; không có SYSTEM thì trả mã -10, không gửi khung đen, báo "cài dịch vụ" | `InputInjector.ProcessControlEvent`; `openuu_dxgi_capturer_grab_bgra`; `ScreenCaptureEngine.CaptureLoop` (capRc == -10) **[KC]** |
| **Cửa sổ elevated** | Chế độ user: chặn input + cảnh báo, có nút "Elevate" khởi động lại app bằng quyền admin. Dịch vụ SYSTEM: không bị UIPI | `WarnUipiBlocked`, `IsProcessElevated` **[KC]** |
| **Minimize lúc bắt đầu** | Restore tất cả cửa sổ minimize của app khi bắt đầu chia sẻ | `AddSharedApp`, `RestoreMinimizedAppWindows` **[KC]** |
| **Minimize trong lúc stream** | Cửa sổ biến khỏi topology → proxy bị đóng; cửa sổ con minimize mà thành foreground thì được restore | `SyncAppWindows` **[KC]** |
| **App tự thoát** | Cửa sổ biến mất → engine huỷ → topology không còn → proxy đóng. App id vẫn nằm trong tập chia sẻ (chỉ bị gỡ khi người dùng dừng cửa sổ thường cuối cùng) | **[KC]** cho luồng; **[SL]**: nếu app chạy lại, cửa sổ mới sẽ tự xuất hiện lại |
| **Splash screen** | Không có xử lý riêng; chỉ ngưỡng kích thước (≥130×100) và quy tắc chọn cửa sổ chính (tiêu đề trùng tên app, rồi lớn nhất). Splash nhỏ không tiêu đề dạng `WS_POPUP` có thể bị coi là popup | `FetchTrackedWindows`, `PickPreferredPrimaryWindow` **[KC]**; hệ quả **[SL]** |
| **Nhiều cửa sổ một app** | Tất cả cửa sổ thường đều được stream, mỗi cái một proxy, `kind=1` với parent = cửa sổ chính | `PublishTopology` **[KC]** |
| **Launcher / tiến trình con** | PID con cháu (tối đa 8 cấp) của PID đang chia sẻ cũng được tính; app id suy ra từ exe để gom tiến trình anh em | `ExpandDescendantPids`, `ResolveProcessMetadata` **[KC]** |
| **UWP** | Khung `ApplicationFrameWindow` được giữ, PID thật lấy từ `CoreWindow` con; cửa sổ cloak bị bỏ | `ResolveEffectiveWindowPid`, `IsWindowCloaked` **[KC]** |
| **App treo** | Thăm dò `WM_NULL` 35 ms trước PrintWindow, dự phòng BitBlt màn hình | `openuu_capture_hwnd_bgra` **[KC]** |
| **Game / fullscreen** | Không có xử lý | **[KC]** (không tìm thấy) |
| **Cửa sổ ở desktop ảo khác** | Cloak → bị bỏ | **[KC]** |

---

## 7. Giới hạn và việc còn thiếu

Không có `TODO`/`FIXME` trong code Windows/macOS/Linux liên quan (đã grep). Các giới hạn thấy được từ code:

1. **Không có UAC trong chế độ từng cửa sổ** (chỉ Full Desktop). **[KC]**
2. **Không có hook sự kiện**: menu mở bằng phím tắt trên host, hoặc popup do app tự mở không kèm input, chỉ được thấy ở lần poll 650 ms. **[KC]** cho cơ chế; độ trễ là **[SL]**.
3. **Capture CPU/GDI**: tốn CPU, gọi đồng bộ vào luồng UI của app, không zero-copy; giới hạn fps 60 và độ phân giải theo mạng. **[KC]** cho đường code; hiệu năng là **[SL]**.
4. **Không có z-order trên client** (Windows host không điền `z_order`). **[KC]**
5. **Maximize/minimize không đồng bộ hai chiều**; vị trí cửa sổ chính không đồng bộ. **[KC]**
6. **Input dựa vào việc cửa sổ nằm trên cùng trên host** (SendInput toàn màn hình). **[SL]**
7. **App khởi chạy từ dịch vụ có thể chạy dưới SYSTEM** (không thấy dùng token user). **[SL]**
8. **Game fullscreen độc quyền**: không hỗ trợ. **[SL]**
9. Wayland ngoài GNOME: không có chế độ từng cửa sổ. **[SL]**

---

## 8. Gợi ý cho Lunaris

Xếp theo ưu tiên (tác dụng / công sức). Mỗi mục: vấn đề của Lunaris → ý tưởng → vì sao giúp → rủi ro.

### P1. Đường dự phòng `PrintWindow(PW_RENDERFULLCONTENT)` cho cửa sổ WGC ra khung đen / chỉ khung đầu (Chromium/CEF, NVIDIA app)

- **Ý tưởng**: giữ WGC là đường chính. Phát hiện "WGC hỏng" cho một cửa sổ: (a) chưa có khung nào sau N ms, (b) chỉ có 1 khung rồi im trong khi cửa sổ là foreground và có input, hoặc (c) khung toàn đen (lấy mẫu vài pixel trên GPU hoặc từ bản copy nhỏ). Khi đó chuyển cửa sổ đó sang capture bằng `PrintWindow(PW_RENDERFULLCONTENT)` ở fps thấp hơn (vd. 30), thêm bước so hash để bỏ khung không đổi, như OpenUU làm.
- **Vì sao giúp**: OpenUU chụp Chrome/Electron/WeChat chỉ bằng đường này (**[KC]** không có WGC trong `apps/windows`). `PW_RENDERFULLCONTENT` buộc DWM dựng cả nội dung DirectComposition (**[SL]**, hiểu biết chung về Windows). Ngoài ra **PrintWindow không bị SYSTEM chặn như WGC**, nên có thể chạy ngay trong agent (nếu agent ở session của user — xem P6) hoặc trong helper hiện có, không cần đổi kênh texture.
- **Cách đặt**: chỗ hợp lý là trong helper (`wgc_helper.rs`), vì helper đã chạy bằng token user trong session của user; helper ghi ảnh BGRA vào cùng texture dùng chung (upload CPU→GPU) để phía agent không phải đổi. **[SL]**
- **Phải làm như OpenUU**: thăm dò `SendMessageTimeout(WM_NULL, SMTO_ABORTIFHUNG, ~35 ms)` trước mỗi PrintWindow; crop theo `DWMWA_EXTENDED_FRAME_BOUNDS`; bù tỉ lệ cho cửa sổ DPI-virtualized; copy 1:1 không dùng HALFTONE.
- **Rủi ro**: tốn CPU (copy GDI + upload) và làm chậm luồng UI của app ở fps cao; không dùng cho game. Chỉ nên là dự phòng theo từng cửa sổ, có log khi chuyển để biết app nào cần.

### P2. "Khung đầu tiên bảo đảm" và "keyframe từ khung cuối" (Chromium chỉ hiện khung đầu, cửa sổ tĩnh, dialog mở lại bị trống)

- **Ý tưởng**: (1) sau khi bắt đầu capture một cửa sổ, nếu tới 140/450/900 ms vẫn chưa có khung, lấy một ảnh một lần (PrintWindow, hoặc WGC "tạo item mới rồi lấy một khung") và mã hoá thành IDR; (2) khi viewer gửi PLI / yêu cầu keyframe cho một slot, **mã hoá lại khung cuối đã giữ thành IDR ngay**, không chờ WGC ra khung mới; (3) sau IDR gửi thêm một loạt khung (OpenUU: 14 khung) dù nội dung tĩnh, và một khung "keep-fresh" mỗi ~250 ms khi tĩnh.
- **Vì sao giúp**: OpenUU macOS làm đúng (1) và (2) (`ScreenCaptureEngine.swift`, `requestKeyframeOnQueue` và đoạn thử lại 140/450/900 ms — **[KC]**); Windows làm (3) (`CaptureLoop` — **[KC]**). Lunaris đã lặp khung cuối khi WGC im (`windows_wgc.rs` doc đầu file), nhưng nếu khung đầu là đen thì lặp cũng đen, và decoder bên viewer có thể đang chờ IDR. (1)+(2) xử lý đúng các trường hợp này.
- **Rủi ro**: thấp. Chú ý không tạo IDR liên tục khi mạng nghẽn (OpenUU gộp IDR tối đa 1 lần / 3 s trên relay).

### P3. Kích thước logic trong mỗi khung, tạo cửa sổ viewer khi có khung đầu (cửa sổ đen lúc mở, maximize, nhảy kích thước)

- **Ý tưởng**: mang kích thước logic của cửa sổ (pixel vật lý / DPI, ×2 để giữ nửa điểm) **kèm theo khung video** (với Lunaris: trong RTP header extension hoặc một message nhỏ trên data channel gắn số khung), và chỉ hiện cửa sổ slot trên client khi khung giải mã đầu tiên tới.
- **Vì sao giúp**: OpenUU dùng header video 23 byte chứa width/height logic (`core/protocol.rs` — **[KC]**) và `EnsureProxyWindow` khi có khung đầu (**[KC]**), nên không có cửa sổ trống và kích thước luôn khớp nội dung. Lunaris poll `window_state` mỗi 100 ms nên kích thước và nội dung có thể lệch nhau một nhịp.
- **Rủi ro**: trung bình — đổi giao thức giữa agent và client-qml, cần tương thích ngược.

### P4. Maximize: làm như OpenUU — maximize ở viewer chỉ là phóng to cục bộ, resize chỉ khi kéo viền xong

- **Ý tưởng**: chỉ gửi `resize_window` một lần ở cuối thao tác kéo viền (tương đương `WM_EXITSIZEMOVE`), bỏ qua thay đổi kích thước do đổi DPI giữa hai màn hình (chặn ~600 ms), do code đặt, do maximize/minimize; host bỏ qua resize nếu cửa sổ host đang maximize. Không nhận kích thước từ xa trong ~750 ms sau khi người dùng resize.
- **Vì sao giúp**: tránh vòng lặp "viewer resize → host resize → khung mới → viewer resize". OpenUU: `ProxyWindow.WndProc`, `OnWindowSizeChanged`, `SyncRemoteFrameSize`, `InputInjector` nhánh `resize_window` (**[KC]**). Lunaris hiện gửi `maximized` trong `resize_window` (main.qml ~dòng 1790) — có thể giữ, nhưng nên giữ các chặn thời gian và điều kiện trên.
- **Rủi ro**: thấp. Mất tính năng "maximize thật trên host" nếu Lunaris đang muốn có; có thể giữ như một tuỳ chọn.

### P5. Đóng cửa sổ viewer ≠ đóng app: cơ chế suppress (closing the app)

- **Ý tưởng**: tách hai hành động: "đóng cửa sổ xem" (host ngừng stream cửa sổ đó và đưa vào danh sách suppress, app vẫn chạy) và "đóng cửa sổ thật" (`WM_CLOSE`), "thoát app" (`CloseMainWindow` rồi kill sau timeout), "buộc thoát". Bỏ suppress khi cửa sổ đổi tiêu đề/kích thước, thành foreground sau một tương tác mới, hoặc nhảy lên trước.
- **Vì sao giúp**: OpenUU `StopWindow` + đoạn `_suppressedWindows` trong `SyncAppWindows`, `ExecuteAppAction` (**[KC]**). Tránh việc dialog/cửa sổ phụ bị mở lại ngay sau khi người dùng đóng proxy, và cho người dùng chọn rõ ràng.
- **Rủi ro**: thấp; cần thêm UI (menu trên thanh tiêu đề) và lưu trạng thái suppress theo phiên.

### P6. Mô hình tiến trình: một "session host" chạy SYSTEM trong session của user (UAC, cửa sổ elevated, độ bền)

- **Ý tưởng**: như OpenUU, dịch vụ session 0 chỉ giám sát; công việc thật chạy trong một tiến trình SYSTEM được đặt vào session console (`DuplicateTokenEx` + `SetTokenInformation(TokenSessionId)` + `CreateProcessAsUser` vào `winsta0\default`), có circuit breaker khi tiến trình con chết liên tục, khởi động lại khi đổi session.
- **Vì sao giúp**: tiến trình đó vừa là SYSTEM (không bị UIPI, mở được desktop Winlogon cho UAC, `SendSAS`), vừa ở trong session của user (GDI/PrintWindow/SendInput dùng được). OpenUU: `OpenUUWindowsService.LaunchHostWorkerInSession` (**[KC]**). WGC vẫn cần token user, nên Lunaris vẫn giữ helper cho WGC.
- **Rủi ro**: cao — thay đổi kiến trúc agent; Lunaris có thể đã làm tương đương (cần kiểm tra agent hiện tại trước khi làm). Bài học phụ: khi khởi chạy app từ agent SYSTEM, **luôn dùng token user** (OpenUU dường như không làm, xem mục 1.4 — **[SL]**).

### P7. UAC trong chế độ từng cửa sổ

- **Quan sát**: OpenUU **không** giải quyết, chỉ chặn input và bảo người dùng mở Full Desktop (**[KC]**). Cách Lunaris vừa làm (crop vùng DXGI cho hộp UAC) đã đi xa hơn OpenUU.
- **Gợi ý nhỏ**: học hai chi tiết: (1) khi capture không truy cập được desktop secure thì **không gửi khung đen**, giữ khung cuối và báo trạng thái; (2) khi vừa chuyển desktop, dùng một khung GDI BitBlt ngay trong lúc DXGI đang dựng lại để hộp UAC hiện tức thì (`openuu_dxgi_capturer_grab_bgra` — **[KC]**). Đồng thời bỏ input từng cửa sổ khi input desktop không phải Default (tránh click lạc vào secure desktop), trừ input dành cho slot UAC.
- **Rủi ro**: thấp.

### P8. Minimize

- **Ý tưởng**: khi bắt đầu phiên, restore mọi cửa sổ minimize của app (kể cả cửa sổ không tiêu đề của cùng cây tiến trình); trước khi đưa input vào một cửa sổ minimize thì restore; nếu một cửa sổ con minimize của app trở thành foreground thì restore. Khi người ở host minimize trong lúc stream: OpenUU đóng proxy; Lunaris có thể làm tốt hơn: giữ cửa sổ viewer với khung cuối + lớp phủ "đã thu nhỏ trên máy chủ", và restore khi người xem click.
- **Vì sao giúp**: WGC và PrintWindow đều không có nội dung khi minimize (OpenUU `openuu_capture_hwnd_bgra` trả 0 khi `IsIconic` — **[KC]**).
- **Rủi ro**: thấp; restore có thể làm phiền người ngồi ở máy host.

### P9. Phát hiện popup/menu nhanh hơn mà không cần poll dày

- **Ý tưởng**: giữ poll chậm (OpenUU 650 ms) nhưng thêm "đồng bộ nhanh 110 ms sau mỗi input của viewer" (OpenUU `NotifyWindowInteracted` — **[KC]**). Lunaris có thể tốt hơn OpenUU bằng `SetWinEventHook` (`EVENT_OBJECT_SHOW/HIDE/DESTROY`, `EVENT_SYSTEM_MENUPOPUPSTART/END`, `EVENT_SYSTEM_FOREGROUND`, `EVENT_OBJECT_LOCATIONCHANGE`) lọc theo PID — OpenUU **không** dùng hook (**[KC]**), đây là ý của người viết (**[SL]**).
- **Bộ lọc nên chép ý tưởng**: cloak, tool window không appwindow, lớp `#32768`, `WS_POPUP` + `WS_EX_TOOLWINDOW/NOACTIVATE`, popup không tiêu đề < 420×460, ngưỡng kích thước tối thiểu cho menu, danh sách lớp hệ thống bỏ qua, cây PID con cháu cho launcher, PID thật của khung UWP (mục 2.1).
- **Rủi ro**: hook chạy trong session của user (không chạy từ session 0); cần luồng có message loop.

### P10. Giới hạn 3 slot → stream theo từng cửa sổ

- **Ý tưởng**: OpenUU không có giới hạn slot: mỗi cửa sổ một stream video và một encoder, client tự tạo cửa sổ khi gặp `window_id` mới (**[KC]**). Với WebRTC, Lunaris khó thêm track động (cần renegotiation), nên có thể giữ slot nhưng: ưu tiên slot cho cửa sổ mới nhất/foreground, và với **menu/popup nhỏ** thì cân nhắc vẽ chồng lên cửa sổ cha (như client GTK4 của OpenUU làm bằng `gtk4::Fixed` — **[KC]**) để tiết kiệm slot và tránh vấn đề đặt vị trí cửa sổ trên Wayland.
- **Rủi ro**: trung bình; popup vẽ chồng không thể vượt ra ngoài viền cửa sổ cha.

### P11. Frame pacing

- **Quan sát**: OpenUU **không** có pacing tinh vi: ngủ cố định 1000/fps, bỏ khung trùng bằng hash, keep-fresh 250 ms; mượt nhờ giảm fps/độ phân giải theo RTT và nghẽn, và nhờ bỏ khung P theo từng cửa sổ khi hàng đợi QUIC đầy rồi reset stream ở IDR (**[KC]**). Pipeline WGC + encoder GPU của Lunaris về lý thuyết tốt hơn (**[SL]**).
- **Ý đáng học**: tách nghẽn **theo từng cửa sổ** — một dialog lớn không làm cửa sổ chính bị giật; sau khi nghẽn thì bỏ khung P cho tới IDR thay vì gửi dồn. Ngoài ra, không gửi khung P "rỗng" quá thường xuyên khi tĩnh (250 ms là đủ giữ decoder sống).
- **Rủi ro**: thấp.

### P12. Game / fullscreen

- **Quan sát**: OpenUU không có gì để học ở đây (**[KC]** không có xử lý). Gợi ý của người viết (**[SL]**): khi cửa sổ app phủ kín màn hình (bounds = bounds màn hình, không viền) hoặc WGC/PrintWindow ra đen trong khi app là foreground, chuyển cửa sổ đó sang DXGI Desktop Duplication của màn hình chứa nó và crop theo bounds cửa sổ — cùng cơ chế crop vùng DXGI mà Lunaris vừa thêm cho UAC.
- **Rủi ro**: trung bình; nội dung của cửa sổ khác đè lên sẽ lọt vào hình (chấp nhận được khi app đang fullscreen).

---

## Phụ lục: các file OpenUU đã đọc

- `proto/openuu.proto`
- `README.md` (mục Single-App Window Mode, Platforms), `CHANGELOG.md` (grep)
- `apps/windows/OpenUUApp/Host/WindowCatalog.cs`, `MultiWindowCaptureManager.cs`, `ScreenCaptureEngine.cs`, `InputInjector.cs`
- `apps/windows/OpenUUApp/Shared/Win32Interop.cs` (`IsFloatingMenuOrPopup`, `ExpandDescendantPids`, `GetInputDesktopState`, `IsProcessElevated`), `OpenUUModels.cs` (`WindowTopologyItem`)
- `apps/windows/native/openuu_win_media.cpp` (`openuu_capture_hwnd_bgra`, `openuu_get_input_desktop_state`, `openuu_dxgi_capturer_grab_bgra`)
- `apps/windows/OpenUUApp/Service/OpenUUWindowsService.cs`, `ServiceHostWorker.cs`
- `apps/windows/OpenUUApp/App/AppState.cs` (dispatch message điều khiển)
- `apps/windows/OpenUUApp/Client/RemotePeerSession.cs`, `ProxyWindow.xaml.cs`, `VideoDisplayRenderer.cs`
- `apps/macos/Sources/OpenUUApp/Host/MultiWindowCaptureManager.swift`, `ScreenCaptureEngine.swift`; `Client/ProxyWindowController.swift` (grep)
- `crates/openuu-core/src/protocol.rs`, `transport.rs`
- `crates/openuu-linux/src/host/x11_backend.rs`, `wayland_gnome.rs`, `manager.rs`; `client/proxy_window.rs`, `key_router.rs` (doc đầu file)
