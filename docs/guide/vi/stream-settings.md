# Cài đặt hình, tiếng và stream

Lunaris tự chọn cài đặt phù hợp, nên đa số người dùng không cần tới trang này. Hãy xem khi hình chậm hoặc mờ, hoặc khi bạn muốn tận dụng mạng nhanh.

## Đổi hình khi đang trong phiên

![Menu Hình ảnh của phiên](../images/stream-settings-app-picture-vi.webp)

1. Trên thanh của phiên, bấm **Hình ảnh**.
2. Bấm **Chất lượng hình**.
3. Chọn một mục:

| Mục | Tác dụng | Khi nào dùng |
|---|---|---|
| **Tự động (khuyên dùng)** | Hình vừa với màn hình hai máy, tối đa 120 hình mỗi giây. | Hầu như mọi lúc. |
| **Ưu tiên mượt** | Tối đa 1080p, nhẹ cho mạng. | Mạng chậm, chơi game, xem video. |
| **Ưu tiên nét** | Đủ kích thước, 60 hình mỗi giây, tốn dữ liệu hơn. | Đọc chữ, làm văn phòng, thiết kế. |

Thay đổi có hiệu lực ngay và được nhớ cho máy này. Nếu bạn tự sửa một dòng trong menu, chất lượng thành **Tùy chỉnh**.

## Gợi ý sẵn

| Bạn cần | Hãy chọn |
|---|---|
| Mạng chậm hoặc dùng 4G/5G | **Ưu tiên mượt**. Vẫn chậm: **Độ phân giải** 720p, **Tốc độ khung hình** 30. Trong ứng dụng chọn thêm **Bitrate** → **Tự động (tiết kiệm)**. |
| Làm văn phòng, chữ nhỏ | **Ưu tiên nét**. Nếu chữ màu bị nhòe, đặt **Chroma** là 4:4:4. |
| Chơi game | **Ưu tiên mượt**, hoặc **Độ phân giải** 1080p với **Tốc độ khung hình** cao nhất mà hai màn hình hiện được. Nên cắm dây mạng, không dùng Wi-Fi. Xem tiếp [Bàn phím, chuột và tay cầm](keyboard-and-mouse.md). |
| Xem video | **Tự động (khuyên dùng)**. |

## Đặt trước khi kết nối

### Một máy

- Trong ứng dụng: mở menu ba chấm của máy, chọn **Cài đặt stream…**.
- Trên trang web: mở menu ba chấm của máy, chọn **Cài đặt stream**.

![Cài đặt stream của một máy trong ứng dụng](../images/stream-settings-app-dialog-vi.webp)

Xong thì bấm **Lưu**. Cài đặt có hiệu lực từ lần kết nối sau. **Dùng mặc định** bỏ cài đặt riêng của máy đó.

### Mọi máy

- Trong ứng dụng: mở **Cài đặt**, xem mục **Hình ảnh**. Xem [Cài đặt của ứng dụng](app-settings.md).
- Trên trang web: bấm **Cài đặt stream mặc định** phía trên danh sách máy.

![Cài đặt stream mặc định trên trang web](../images/stream-settings-web-dialog-vi.webp)

Các cài đặt này dùng cho mọi máy chưa có cài đặt riêng.

> **Lưu ý:** Ứng dụng và trang web giữ cài đặt riêng của mình. Khi trang web mở một máy trong ứng dụng, nó gửi kèm cài đặt của nó.

## Mọi cài đặt khác của phiên

Trong phiên, bấm **Thêm** (ba chấm) → **Cài đặt phiên…**.

![Cài đặt phiên trong ứng dụng](../images/stream-settings-app-session-vi.webp)

Trong ứng dụng, hầu hết thay đổi có hiệu lực ngay. Trang web mở cửa sổ cài đặt đầy đủ; ở đó hãy bấm **Áp dụng**.

## Hình ảnh

Các mục này nằm ở phần **Video**. Trong ứng dụng, một số mục nằm dưới **Codec, chroma, giải mã và các mục khác**.

| Cài đặt | Tác dụng | Mặc định | Khi nào nên đổi |
|---|---|---|---|
| **Độ phân giải** | Kích thước hình được gửi. **Gốc** là đúng kích thước màn hình máy kia. Ứng dụng còn có **Theo màn hình này**: bằng số điểm ảnh của màn hình bạn. | Ứng dụng: 1080p. Web: **Gốc** | Giảm khi mạng chậm. |
| **Tốc độ khung hình** | Số hình mỗi giây. **Theo màn hình** là theo màn hình của bạn. | Ứng dụng: **Theo màn hình**; trang web tự chọn mức hợp với màn hình của bạn | 30 khi mạng chậm; cao hơn khi chơi game. |
| **Bitrate** | Lượng dữ liệu hình được dùng. | Ứng dụng: **Tự động (cân bằng)**. Web: 15 Mbps | Giảm khi hình bị giật. |
| **Codec** | Kiểu nén hình. H.265 và AV1 đẹp hơn với cùng lượng dữ liệu, nhưng không phải thiết bị nào cũng dùng được. | Ứng dụng: H.264. Web: **Tự động** | Thử H.265 hoặc AV1 khi mạng chậm. Quay về H.264 nếu hình bị vỡ. |
| **Chroma** | 4:4:4 giữ màu của từng điểm ảnh, chữ màu rõ hơn. Cần H.264, và máy kia có card NVIDIA hoặc chạy Linux. | 4:2:0 | Chữ màu nhỏ, thiết kế. |
| **Bộ giải mã** (ứng dụng) | Bộ phận giải nén hình trên máy bạn. | **Tự động (GPU)** | Chọn **Phần mềm** nếu hình đen hoặc bị vỡ. |
| **V-Sync (đồng bộ dọc)** (ứng dụng trên Linux) | Chờ đến lần làm mới tiếp theo của màn hình. | Tắt | Bật nếu hình bị xé ngang. |
| **Vẽ bằng canvas** (web) | Một cách vẽ hình khác. | Tắt | Chỉ khi hình hiện không đúng trong trình duyệt. |

Trong ứng dụng, **Bitrate** có ba mức tự động chạy theo mạng: **Tự động (tiết kiệm)**, **Tự động (cân bằng)** và **Tự động (nét nhất)**. Mức cố định chỉ tốt hơn khi mạng luôn đủ sức.

## Hiển thị

| Cài đặt | Tác dụng | Mặc định |
|---|---|---|
| **Chế độ hiển thị** | **Vừa cửa sổ** hiện trọn hình. **Lấp đầy cửa sổ** không có viền đen nhưng cắt bớt hình. **Kéo giãn** làm đổi tỷ lệ. **Kích thước gốc** hiện đúng từng điểm ảnh. | **Vừa cửa sổ** |
| **Hiện thông số** | Hiện thông số kết nối trên hình. Xem [Điều khiển máy tính](session.md#xem-thông-số-kết-nối). | Tắt |

## Âm thanh

| Cài đặt | Tác dụng | Mặc định |
|---|---|---|
| **Phát âm thanh** | Tiếng của máy kia phát trên thiết bị của bạn. | Bật |
| **Âm lượng** | Tiếng to hay nhỏ ở phía bạn. | 100% |
| **Tắt tiếng máy được điều khiển** | Loa máy kia im lặng khi bạn kết nối; bạn vẫn nghe được. | Tắt |
| **Micro của máy được điều khiển** | Gửi thêm tiếng micro của máy đó thu được. Có hiệu lực từ lần kết nối sau. Chỉ cho máy Linux. | Tắt |

> **Lưu ý:** Hãy báo cho người ở gần máy kia trước khi bật micro của máy đó.

## Clipboard và file

| Cài đặt | Tác dụng | Mặc định |
|---|---|---|
| **Đồng bộ clipboard** | Chữ sao chép ở máy này dán được ở máy kia. | Bật |
| **Truyền file** | Cho phép gửi và nhận file. Xem [File và bộ nhớ tạm](files.md). | Bật |

## Máy được điều khiển

| Cài đặt | Tác dụng | Mặc định |
|---|---|---|
| **Che màn hình máy tính** | Người ở máy đó không thấy bạn làm gì. Cần Windows 10 bản 2004 trở lên. | Tắt |
| **Bộ mã hoá** | Bộ phận nén hình của máy kia. | **Tự động (khuyên dùng)** |

Giữ nguyên **Bộ mã hoá**, trừ khi hình đen hoặc bị vỡ; khi đó hãy thử **Phần mềm**.

## Mạng

![Các đường kết nối có thể chọn](../images/stream-settings-app-advanced-vi.webp)

Trong ứng dụng, mục này ở **Nâng cao** → **Mạng**.

| **Đường kết nối** | Tác dụng |
|---|---|
| **Tự động** | Tự tìm đường tốt nhất. Đây là mặc định. |
| **Chỉ LAN / VPN** | Không bao giờ đi qua Internet. Ở nơi khác sẽ không kết nối được. |
| **Chỉ đi thẳng** | Đi thẳng giữa hai máy, không qua relay. |
| **Chỉ qua relay** | Luôn đi qua relay. Dùng khi đường thẳng bị chặn. |

Ứng dụng nhớ mục này theo từng máy. Trang web nhớ cho cả trình duyệt. Khi kết nối bằng ID thì không có mục này.

Cài đặt chuột, bàn phím và tay cầm có ở [Bàn phím, chuột và tay cầm](keyboard-and-mouse.md), cài đặt cho từng chương trình có ở [Mở riêng một ứng dụng](application-windows.md).

## Nếu không được

| Vấn đề | Cách xử lý |
|---|---|
| Hình bị giật | Chọn **Ưu tiên mượt**. Ngồi gần Wi-Fi hơn hoặc cắm dây mạng. |
| Hình đen hoặc bị vỡ | Đặt **Codec** là H.264. Trong ứng dụng, đặt thêm **Bộ giải mã** là **Phần mềm**. |
| Chữ mờ | Chọn **Ưu tiên nét**, và kiểm tra **Chế độ hiển thị** là **Vừa cửa sổ**. |
| Không có tiếng | Kiểm tra **Âm thanh** trong menu **Thêm** và **Âm lượng**. |
| Đổi xong thì không kết nối được | Đặt lại **Đường kết nối** là **Tự động**. |
| Không nhớ đã đổi gì | Trong ứng dụng chọn **Cài đặt stream…** → **Dùng mặc định**. |
