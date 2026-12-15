# Cửa sổ ứng dụng (app windows) khi host là macOS — nghiên cứu

Ngày: 2026-12-15. Trạng thái: đã thử trên máy Mac `huy@192.168.10.52`
(macOS 15.7.4, Intel + AMD, màn hình 1920x1080 tỉ lệ 1) bằng một chương
trình Swift nhỏ chạy trong phiên GUI (`devapp.sh`); kết quả ở mục 8.

## 1. Hiện trạng

- Agent macOS (phase 1) đã có: quay toàn màn hình bằng ScreenCaptureKit
  (`lunaris-media/src/capture/macos.rs`, objc2, IOSurface → VideoToolbox
  zero-copy), mã hoá VideoToolbox, chuột phím CGEvent (`input_macos.rs`,
  quyền Accessibility), âm thanh SCK.
- App windows: `agent/src/apps.rs` và `agent/src/app_icons.rs` trên macOS
  rơi vào nhánh `cfg(not(any(windows, linux)))`: `supported() == false`,
  `launch` trả lỗi "only offered by Windows hosts". Phần còn lại của luồng
  (`app_popups.rs` với slot popup, `window_state`, `window_icon`, client
  mở mỗi cửa sổ một viewer, `window:<id>` làm display id) độc lập nền tảng,
  dùng lại được.
- Quyền: không cần quyền mới. Screen Recording (đã xin cho agent) và
  Accessibility (đã xin cho input) là đủ cho cả danh sách, quay và điều
  khiển cửa sổ.

## 2. Ánh xạ từng hàm của `apps.rs` sang API macOS

| Hàm (platform) | macOS |
|---|---|
| `installed_programs` | Quét `/Applications`, `/System/Applications`, `~/Applications` (một cấp và thư mục con một cấp) lấy `*.app`; `Info.plist`: `CFBundleDisplayName`/`CFBundleName`, `CFBundleIdentifier`. `apps.json` giữ `path` = đường dẫn `.app`. |
| `icon_of` | `NSWorkspace.iconForFile(path)` → `NSBitmapImageRep` PNG 256 px (có sẵn cả icon app hệ thống, không phải đọc `.icns`). |
| `launch` | `NSWorkspace.openApplication(at:configuration:)` (hoặc `open -a <path>`). App đã chạy mà không có cửa sổ: `open` gửi Apple Event "reopen", đa số app mở cửa sổ mới (Finder, Safari, TextEdit). |
| `running_programs` | `NSWorkspace.runningApplications` → `bundleURL`/`executableURL`, pid. |
| `top_level_windows` | `CGWindowListCopyWindowInfo(kCGWindowListOptionAll \| ExcludeDesktopElements)`: `kCGWindowNumber` (CGWindowID, làm handle), `kCGWindowOwnerPID`, `kCGWindowLayer` (0 = cửa sổ thường), `kCGWindowBounds` (điểm, gốc trên-trái của màn hình chính), `kCGWindowName` (cần Screen Recording), `kCGWindowIsOnscreen`. Đồng bộ, vài ms: hợp cho việc agent hỏi liên tục. `SCShareableContent` chỉ dùng khi bắt đầu quay (lấy `SCWindow` theo id). |
| `window_state` | AX: `AXMinimized`, `AXFullScreen`, `AXFocused`/`AXMain`; "maximized" trên mac là *zoom*: so khung cửa sổ với `NSScreen.visibleFrame` (không có cờ riêng). Cửa sổ con: AX `AXSubrole` = `AXDialog`/`AXSystemDialog`/`AXFloatingWindow` → kind dialog (slot popup như Windows). |
| `bring_to_front` | `NSRunningApplication.activate` + AX `AXRaise` trên cửa sổ đó. |
| `restore_if_minimized` | AX set `AXMinimized = false`. |
| `resize` | AX set `AXPosition`/`AXSize` (điểm); maximized = đặt khung bằng `visibleFrame` của màn hình (như Option-click nút zoom), không dùng full screen (nó chuyển cửa sổ sang Space riêng). |
| `close` | AX lấy `AXCloseButton` rồi `AXPress`. |
| `hit_under_pointer` / di chuyển | `AXUIElementCopyElementAtPosition`; thanh tiêu đề: vùng cao ~28 pt trên cùng khung cửa sổ trừ các nút (role `AXButton`) và toolbar. |
| `in_move_size` | Không có sự kiện công khai: chuột trái đang giữ (`CGEventSourceButtonState`) và khung cửa sổ đổi chỗ (như cách cũ của Linux). |
| CGWindowID ↔ AXUIElement | `_AXUIElementGetWindow` (riêng của Apple, không tài liệu; AltTab, Rectangle, yabai dùng, có từ 10.5). Ngoài sandbox là chạy (agent không sandbox). Phương án dự phòng: so pid + khung + tiêu đề. |

## 3. Quay một cửa sổ

- `SCContentFilter(desktopIndependentWindow: SCWindow)`: chỉ cửa sổ đó, kể
  cả khi bị cửa sổ khác che hoặc ở Space khác; không quay được khi thu nhỏ
  (như Windows: agent bỏ thu nhỏ trước). `SCStreamConfiguration`:
  `width/height` = khung × `backingScaleFactor` (Retina 2x), `showsCursor`
  tắt (viewer tự vẽ con trỏ, như hiện nay), `ignoreShadowsSingleWindow`
  (macOS 14+) để bỏ bóng: ảnh đúng bằng khung, không phải cắt như Mutter.
- Đổi kích thước: `SCStream.updateConfiguration` đổi `width/height` ngay
  trên stream đang chạy (không phải mở stream mới như PipeWire) →
  `CaptureReinit` chỉ làm lại encoder, như `KwinWindowCapture`.
- Phần dùng lại: đường IOSurface → VideoToolbox của `macos.rs`; chỉ khác
  bộ lọc và cấu hình. Ước tính một `MacWindowCapture` khoảng 250 dòng.

## 4. Menu, sheet, popup

- Menu chuột phải, menu thả xuống (`NSPopUpButton`), tooltip là cửa sổ
  riêng ở layer 101 (`kCGPopUpMenuWindowLevel`) của chính tiến trình app:
  `desktopIndependentWindow` không có chúng (giống KDE/GNOME).
- `includeChildWindows` (macOS 14.2+) đưa cửa sổ con (`addChildWindow`:
  sheet, popover) vào; có báo lỗi kích thước trên diễn đàn Apple. Cần thử
  với sheet "Save" và với menu.
- Cách giống GNOME nhưng tốt hơn: khi app có cửa sổ layer 101 chồng lên
  cửa sổ đang quay, đổi bộ lọc của **chính stream đó** bằng
  `SCStream.updateContentFilter` sang
  `SCContentFilter(display:, including: [app], exceptingWindows: [])`
  với `sourceRect` = khung cửa sổ; menu đóng thì đổi lại. Không mở stream
  mới nên gần như không trễ, và bộ lọc theo app nên cửa sổ của app KHÁC
  không lọt vào hình (khác GNOME). Chỉ cửa sổ khác của cùng app chồng lên
  là lọt. Cần thử: độ trễ đổi bộ lọc, kích thước ảnh giữ nguyên.
- Thanh menu trên cùng màn hình (menu bar) là vấn đề riêng của mac:
  nhiều lệnh của app chỉ có ở đó, nằm ngoài cửa sổ nên viewer không có.
  Hướng đề xuất (giai đoạn 2): agent đọc menu bar của app qua AX
  (`AXMenuBar` → `AXMenuBarItem` → `AXMenu` → `AXMenuItem`, tên, phím tắt,
  bật/tắt), gửi cho viewer; viewer hiện thành nút menu (hoặc menu bar thật
  khi client chạy trên mac) và bấm thì agent `AXPress` mục đó. Phím tắt
  (Cmd+S…) đã chạy qua input sẵn có.

## 5. Chuột phím

- Như hiện nay (CGEvent toạ độ toàn cục, điểm): đổi từ toạ độ trong ảnh
  cửa sổ bằng khung cửa sổ (`set_capture_region_for`, như Linux) và chia
  `backingScaleFactor`.
- CGEvent đi vào cửa sổ ở trên cùng tại điểm đó: phải đưa app và cửa sổ
  lên trước khi click (như Windows). Gửi sự kiện thẳng vào tiến trình
  (`CGEventPostToPid`) không cần đưa lên nhưng nhiều app (Chrome, Electron)
  bỏ qua chuột gửi kiểu này: chỉ dùng cho bàn phím nếu cần.
- Nhiều Space / app full screen: đưa cửa sổ lên làm macOS chuyển Space.
  Chấp nhận được (người dùng ở host thấy màn hình chuyển); ghi vào giới hạn.

## 6. Rủi ro

- `_AXUIElementGetWindow` là API riêng: có thể đổi; cần phương án dự phòng.
- macOS 15 hỏi lại quyền quay màn hình theo định kỳ cho app dùng SCK
  không qua picker: đã ảnh hưởng chế độ toàn màn hình, không mới.
- Không có tài khoản Apple Developer: TCC giữ quyền nhờ chứng chỉ tự ký
  (`macos-code-signing`), không đổi gì.
- Máy thử là Hackintosh Intel + AMD: VideoToolbox HEVC cần CompleteFrames
  mỗi khung (đã biết). Không thử được trên Apple Silicon.
- Cửa sổ app khi màn hình khoá: như Linux, gửi viewer sang toàn màn hình.

## 7. Kế hoạch

1. **Thử trên máy Mac** (chạy trong phiên GUI qua `~/lunaris-dev/devapp.sh`,
   vì SCK qua SSH bị từ chối): một chương trình nhỏ liệt kê cửa sổ
   (CGWindowList + AX + `_AXUIElementGetWindow`), quay một cửa sổ
   (`desktopIndependentWindow`, có/không `ignoreShadowsSingleWindow`,
   `includeChildWindows`), mở menu/sheet rồi đổi bộ lọc sang app + sourceRect
   và đo thời gian đổi. Kết quả chốt mục 3–4.
2. **lunaris-media**: `capture/macos_windows.rs` (danh sách, trạng thái,
   hành động qua AX; `MacWindowCapture` theo `window:<CGWindowID>`), test
   đơn vị cho phần đổi toạ độ/khung, test sống bỏ qua mặc định như GNOME.
3. **agent**: `platform` macOS trong `apps.rs` (bảng mục 2), `app_icons.rs`
   (`NSWorkspace` icon), `installed_programs` từ `.app`; web app cho chọn
   app của host macOS.
4. **Menu**: đổi bộ lọc khi có menu (mục 4).
5. **Giai đoạn 2**: menu bar qua AX; client macOS (mỗi viewer có icon Dock
   của app, như `app_icon.rs` trên Linux).

Ước lượng: bước 1 nửa ngày; bước 2–4 vài ngày làm và thử trên máy Mac.

## 8. Kết quả thử trên máy Mac (2026-12-15, TextEdit)

- **Danh sách:** CGWindowList 50 cửa sổ trong 22 ms, nhưng nhiều cửa sổ
  "rác" ở layer 0 (vùng menu bar 1920x24 không hiện, ô 500x500 ở 0,580 của
  các dịch vụ). Danh sách thật lấy theo AX: `AXWindows` của từng app thường
  (`activationPolicy == .regular`), `AXSubrole` `AXStandardWindow`/`AXDialog`;
  `_AXUIElementGetWindow` trả đúng CGWindowID (273). Finder có một
  "cửa sổ" AX là desktop (`AXScrollArea`, không có id): bỏ qua.
- **Quay một cửa sổ:** `desktopIndependentWindow` +
  `ignoreShadowsSingleWindow = true` → ảnh đúng bằng khung (646x418), không
  bóng, không phải cắt. Giữ bóng thì SCK thu nhỏ cửa sổ cho vừa khung: không
  dùng.
- **Menu:** menu chuột phải là cửa sổ layer 101 của app (id 280). Với
  `includeChildWindows = true` menu CÓ trong ảnh của bộ lọc một cửa sổ (ảnh
  vẫn 646x418): không cần đổi bộ lọc như GNOME.
- **Sheet** (Print, 776x624, lớn hơn cửa sổ): `includeChildWindows` lấy
  vùng bao cửa sổ + sheet rồi THU NHỎ cho vừa kích thước đã đặt. Mỗi khung
  hình mang `SCStreamFrameInfo.contentRect` và `.contentScale`: 497x418 và
  0,641 → vùng thật = contentRect / contentScale = 776x652 (đúng vùng bao).
  `contentRect` của bộ lọc mới vẫn chỉ là khung cửa sổ: phải dùng thông tin
  từng khung. Lúc mở, contentScale chạy từ 0,67 xuống 0,64 trong ~0,25 s
  (hiệu ứng): đợi số đứng yên rồi `updateConfiguration` kích thước mới,
  làm lại encoder, và gốc toạ độ input = vùng bao (khung ∪ sheet qua AX).
- **Đổi bộ lọc khi đang chạy** (dự phòng): `updateContentFilter` +
  `updateConfiguration` 60–90 ms, khung mới sau 35–70 ms.
- **AX:** raise, đặt size, zoom (= `visibleFrame`: 0,25 1920x996),
  thu nhỏ/bỏ thu nhỏ đều trả 0; trạng thái thu nhỏ đọc ngay sau lệnh còn cũ
  (hiệu ứng). Escape gửi bằng CGEvent không đóng được sheet Print; nút
  Cancel qua AX thì được.

## 9. Đã làm (nhánh feat/uac-window, chưa commit)

- lunaris-media `capture/macos_windows.rs`: danh sách cửa sổ từ AX
  (`AXWindows` của từng app thường), id = CGWindowID qua `_AXUIElementGetWindow`
  (lấy bằng `dlsym` như OpenUU: macOS nào bỏ hàm này thì chỉ mất id chính
  xác), trạng thái cùng bit với Linux, hành động (raise, min, zoom vào vùng
  dùng được, fullscreen, resize, move, close bằng nút Close của AX), vùng dùng
  được = màn hình trừ menu bar và Dock.
- lunaris-media `MacWindowCapture`: một `SCStream` cho mỗi cửa sổ,
  `desktopIndependentWindow`, `includeChildWindows` (menu chuột phải nằm trong
  hình), bỏ bóng, `captureResolution = best`, `ignoreGlobalClipSingleWindow`,
  không hiện cảnh báo presenter overlay. Đổi cỡ theo cửa sổ (chờ 250 ms ổn
  định rồi `updateConfiguration`, báo `CaptureReinit`). Sheet to hơn cửa sổ:
  đọc `contentRect/contentScale` mỗi khung, vùng input = hợp của cửa sổ và
  sheet. Đã thử: 646x418 → mở Print → 776x652 sau 0,9 s → Cancel → 646x418
  sau 0,3 s.
- agent `mac_apps.rs`: app = bundle `.app` trong /Applications,
  /System/Applications (và Utilities), ~/Applications; bỏ app `LSUIElement`/
  `LSBackgroundOnly`; icon `.icns` → PNG 128 px bằng `sips`; mở bằng
  `open -a`; chương trình đang chạy = `proc_listallpids` + `proc_pidpath`.
- agent `apps.rs`: `mod platform` cho macOS dùng `macos_windows`;
  `frame_hit` và `primary_screen` chuyển ra ngoài để Linux và macOS dùng chung.
- web: máy macOS cũng có danh sách app; câu ghi chú cập nhật.

### Thử với viewer thật (2026-12-15)

- Cửa sổ đang bị quay (SCStream) có ba nút đỏ/vàng/xanh được macOS 15 thay
  bằng viên thuốc "đang chia sẻ" (một cửa sổ con 52x20 của app). Menu của nó
  (Close/Minimize/Move & Resize/Full Screen) là cửa sổ layer 101 của
  `ThemeWidgetControlViewService`, không phải của app. Như OpenUU (chỉ quay
  popup của chính app): không quay menu đó. Viewer vẽ ba nút đè lên viên
  thuốc; agent báo vùng đó là close/min/max (`hit_under_pointer`), viewer làm
  như nút của nó (đóng = nút Close của AX, thu nhỏ viewer, phóng to = zoom vào
  vùng dùng được). Đã thử rồi bỏ: chạy lại luồng với bộ lọc màn hình khi có
  popup của tiến trình khác — phiên thật hỏng khi chọn Minimize trong menu.
- Thu nhỏ trên host (OpenUU ngừng quay cửa sổ thu nhỏ): `window_state` có
  `minimized`, viewer thu nhỏ theo; mở lại viewer → `focus_window` → host bỏ
  thu nhỏ. Trong lúc thu nhỏ luồng giữ hình cuối, không báo lỗi (đã thử: khung
  ngừng 1,7 s rồi chạy tiếp).
- Khung đầu: như OpenUU, chưa có khung sau 140/450/900 ms thì chụp một ảnh
  (`SCScreenshotManager`) thay vào. Luồng cửa sổ giữ màn hình sáng như luồng
  màn hình.
- Lỗi cũ tìm ra khi thử: đường BGRA (`LUNARIS_MAC_ZERO_COPY=0`) đánh số khung
  lại từ 1 mỗi lần nên chỉ khung đầu được coi là mới (bản chạy thật dùng
  zero-copy, không bị). Các kết luận "SCK không gửi khung sau khi đổi bộ lọc"
  ở lần thử popup có thể là do lỗi này.
- Đổi cỡ: trong lúc chờ cỡ mới ổn định, cửa sổ nhỏ hơn luồng được vẽ ở góc
  trên trái, phần còn lại là bộ nhớ cũ (đen, rác). Các khung lệch cỡ giờ không
  gửi đi; viewer giữ hình cũ đến khi luồng theo cỡ mới. Cỡ nội dung giờ tính
  bằng pixel (trước là điểm: sai trên màn Retina).

## 10. OpenUU làm macOS thế nào (đối chiếu mã, `apps/macos/Sources/OpenUUApp/Host/`)

| Việc | OpenUU | Lunaris |
|---|---|---|
| Danh sách cửa sổ | Poll 750 ms, AX (`kAXWindows`, `kAXFocusedWindow`) + `CGWindowListCopyWindowInfo` (`MultiWindowCaptureManager.swift`) | AX, cache 150 ms; CGWindowList chỉ để biết cửa sổ còn sống |
| id cửa sổ | `_AXUIElementGetWindow` qua `dlsym`, không có thì khớp khung, không bao giờ lấy `windows[0]` (`AXWindowLookup.swift`) | giống, qua `dlsym` |
| Quay | Một `SCStream` mỗi cửa sổ, `desktopIndependentWindow`, `queueDepth 6`, `captureResolution .best`, `ignoreShadows/GlobalClip SingleWindow`, `presenterOverlayPrivacyAlertSetting .never`, `scalesToFit` | giống (đã thêm 3 cờ của họ) |
| Menu, popover | Mỗi cửa sổ layer 1–400 đủ lớn (≥ 42x22) là **một stream riêng**, gửi kèm `kind` (main/phụ/popover) và cửa sổ neo; client vẽ popover thành NSWindow nổi | `includeChildWindows`: menu của app nằm trong hình cửa sổ chính, không có cửa sổ riêng ở viewer |
| Popover app tự vẽ (layer 1–99) | BGRA để cắt viền bóng trong suốt | chưa có |
| Cửa sổ ẩn (alpha 0) | bỏ (WeChat để panel alpha 0 trên màn hình) | AX không liệt kê chúng |
| Khung đầu / cửa sổ tĩnh | Không có khung sau 140/450/900 ms thì `SCScreenshotManager` chụp một ảnh; keyframe = mã hoá lại buffer cuối | lặp khung cuối, chưa có ảnh chụp dự phòng |
| Đưa lên trước | `kAXFrontmost` + `NSRunningApplication.activate`, bỏ minimize, `kAXRaise`; không raise lại khi đang có popover | `AXFrontmost` + `AXRaise` |
| Đóng | nút Close của AX (`kAXCloseButtonAttribute` → `kAXPress`) | giống |
| Kích thước | điểm logic, chỉ khi người dùng kéo viền | giống (viewer gửi khi kéo xong) |

Có thể lấy thêm từ OpenUU: (1) ảnh chụp dự phòng khi stream chưa có khung
(cửa sổ ở Space khác); (2) bỏ qua raise khi app đang có popover mở (raise lúc
đó đóng popover); (3) popover tự vẽ của app (layer 1–99, vd. emoji picker)
nằm ngoài `includeChildWindows` thì cần stream riêng như họ.

## Nguồn

- SCContentFilter: https://developer.apple.com/documentation/screencapturekit/sccontentfilter
- init(display:including:exceptingWindows:): https://developer.apple.com/documentation/screencapturekit/sccontentfilter/init(display:including:exceptingwindows:)
- SCStreamConfiguration: https://developer.apple.com/documentation/screencapturekit/scstreamconfiguration
- includeChildWindows / ignoreShadowsSingleWindow (lỗi kích thước): https://developer.apple.com/forums/thread/765360
- Capturing screen content in macOS: https://developer.apple.com/documentation/screencapturekit/capturing-screen-content-in-macos
- WWDC22 10155 (sourceRect, đổi bộ lọc khi đang chạy): https://developer.apple.com/videos/play/wwdc2022/10155/
- Quartz Window Services: https://developer.apple.com/documentation/coregraphics/quartz-window-services
- `_AXUIElementGetWindow` (dùng trong AltTab/Rectangle/yabai): https://tangled.org/pierrelf.com/mct/blob/main/MCT/API/AccessibilityBridge.swift
- Apple DTS: `_AXUIElementGetWindow` không phải API: https://developer.apple.com/forums/thread/706187
- OpenUU (MIT), mã nguồn macOS: https://github.com/onekb/OpenUU/tree/main/apps/macos/Sources/OpenUUApp/Host
