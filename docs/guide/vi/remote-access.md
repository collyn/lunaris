# Truy cập từ bên ngoài

Lúc đầu server chỉ mở được trong mạng của nó. Bật truy cập từ xa, server có một địa chỉ web riêng, mở được trên điện thoại hay máy tính bất kỳ, ở bất cứ đâu.

## Bật truy cập từ xa

Mất khoảng hai phút, không cần cài thêm gì và không phải chỉnh router. Bạn cần là quản trị viên của server, và cần một tài khoản Lunadesk, dịch vụ cấp địa chỉ này. Chưa có thì tạo luôn trong lúc làm.

1. Trên trang web của server, bấm **Bật truy cập từ xa**. Nếu không thấy khung này: **Quản trị → Truy cập từ xa → Bật truy cập từ xa (có hướng dẫn từng bước)**.

   ![Lời mời trên trang danh sách máy](../images/remote-access-offer-vi.webp)

2. Bấm **Bắt đầu**.
3. Bấm **Mở trang Lunadesk** (1). Bạn cũng có thể dùng điện thoại quét mã vuông hiện bên cạnh. Đăng nhập ở đó, hoặc tạo tài khoản.

   ![Mã cần so](../images/remote-access-code-vi.webp)

4. Lunadesk hiện một mã. Chỉ đồng ý khi mã đó giống hệt mã trên trang server của bạn (2).
5. Quay lại trang server. Trang tự chuyển tiếp và hiện địa chỉ của bạn.

   ![Truy cập từ xa đã bật](../images/remote-access-done-vi.webp)

6. Bấm **Bật đăng nhập hai bước** và làm theo hướng dẫn: ở địa chỉ mới, tài khoản của bạn cần có nó. Xem [Tài khoản và xác thực hai bước](account-security.md).

Giờ bạn mở địa chỉ này ở đâu cũng được, và đăng nhập bằng tài khoản Lunaris như thường. Trong ứng dụng, dùng nó làm địa chỉ server: [Đăng nhập vào server](sign-in.md).

## Địa chỉ và cài đặt của nó

**Quản trị → Truy cập từ xa** hiện trạng thái và địa chỉ.

![Trang Truy cập từ xa](../images/remote-access-page-vi.webp)

| Mục | Tác dụng |
|---|---|
| **Xem địa chỉ và mã cho điện thoại** | Hiện lại địa chỉ, kèm mã vuông để mở trên điện thoại. |
| **Trạng thái** | **Đã kết nối** là địa chỉ dùng được. **Đang kết nối lại…** thì bạn không phải làm gì: server tự thử tiếp. |
| **Xác thực hai bước** | Tài khoản chưa bật xác thực hai bước không đăng nhập được ở địa chỉ công khai; phải bật từ trong mạng của server trước. **Không bắt buộc** sẽ bỏ yêu cầu này, không nên dùng. |
| **Huỷ liên kết** | Tắt địa chỉ ngay. Máy và người trong mạng của server không bị ảnh hưởng. |

> **Lưu ý:** qua Lunadesk chỉ có trang web và các tin nhắn để bắt đầu kết nối. Hình ảnh đi thẳng giữa hai máy.

## Các cách khác

| Cách | Hợp khi | Bạn làm gì |
|---|---|---|
| Cloudflare Tunnel của riêng bạn | Bạn có tên miền ở Cloudflare. | **Quản trị → Truy cập từ xa → Cloudflare Tunnel của riêng bạn**, xem bên dưới. |
| VPN | Chỉ thiết bị của bạn cần vào. | Cho cả hai thiết bị vào VPN rồi mở server bằng địa chỉ trong VPN. Không phải chỉnh gì trong Lunaris. |
| Mở cổng trên router | Bạn có địa chỉ IP công khai và rành router. | Chuyển tiếp các [cổng](#các-cổng-cần-mở), và dùng chứng chỉ thật: [HTTPS và chứng chỉ](server-settings.md#https-và-chứng-chỉ). |

### Cloudflare Tunnel của riêng bạn

1. Cài `cloudflared` trên server.
2. Ở Cloudflare, tạo một tunnel, sao chép token của nó, và thêm public hostname trỏ tới `http://localhost:8090`.
3. Trên trang, chọn **Tunnel Cloudflare của tôi (token)**, dán token rồi bấm **Lưu**.

**Tunnel nhanh** cho một địa chỉ ngẫu nhiên để dùng thử.

> **Cảnh báo:** khi đó ai trên Internet cũng mở được trang đăng nhập của bạn. Hãy dùng mật khẩu mạnh và xác thực hai bước.

## Kết nối thẳng và chuyển tiếp

Lunaris luôn thử nối thẳng hai máy trước, vì như vậy nhanh nhất. Một số mạng không cho phép, ví dụ mạng di động hoặc văn phòng quản lý chặt. Khi đó hình phải đi qua một máy chủ chuyển tiếp ở giữa mà cả hai bên đều tới được.

**Quản trị → Máy chủ TURN/STUN** liệt kê những máy chủ hỗ trợ việc này:

![Trang Máy chủ TURN/STUN](../images/remote-access-relays-vi.webp)

- **STUN công khai** cho máy biết địa chỉ công khai của nó, để hai máy tìm thấy nhau. Mặc định bật của Cloudflare. Nó không bao giờ chuyển hình.
- **Có sẵn** là bộ chuyển tiếp ngay trong server của bạn. **Chi tiết** cho biết các cổng và ai đang dùng.

Từ bên ngoài, bộ chuyển tiếp có sẵn chỉ dùng được khi bên ngoài tới được các cổng của nó. Truy cập từ xa qua Lunadesk không mở các cổng này. Nếu ở một số mạng không kết nối được, hãy làm một trong hai cách:

- mở các [cổng](#các-cổng-cần-mở) chuyển tiếp trên router và tường lửa;
- thêm máy chủ chuyển tiếp bạn thuê hoặc tự chạy ở nơi khác: bấm **Thêm server**, điền địa chỉ (bắt đầu bằng `turn:` hoặc `turns:`), tên đăng nhập và mật khẩu. Sau đó bấm **Kiểm tra**.

## Kiểm tra kết nối

Chậm, hay không kết nối được? Hãy để Lunaris đo thử, trên trang web, ngay từ thiết bị bạn đang dùng.

1. Mở menu **⋯** của máy.
2. Chọn **Kiểm tra kết nối**.

![Kết quả kiểm tra kết nối](../images/remote-access-check-vi.webp)

| Dòng | Cần biết |
|---|---|
| **Đường đi** | Trực tiếp qua mạng nội bộ, VPN hoặc internet, hay qua máy chủ chuyển tiếp. Qua chuyển tiếp thì chậm hơn. |
| **Độ trễ khứ hồi** | Tới 40 ms là tốt. Trên 100 ms thì chuột có cảm giác chậm. |
| **Mất gói** | Nên là 0. Mất nhiều thường do Wi-Fi yếu. |
| **Video trên trình duyệt này** | Các loại video mà trình duyệt này phát được. |

Trên máy kia không hiện gì và không có gì thay đổi. Dưới các dòng này, trang gợi ý bạn nên làm gì.

## Nếu chưa được

- **Mã đã hết hạn.** Bấm **Thử lại** để có mã mới.
- **Ở nhà đăng nhập được, ở địa chỉ mới thì không.** Tài khoản của bạn chưa bật xác thực hai bước. Hãy bật khi ở nhà.
- **Trang mở được nhưng không có hình.** Chạy **Kiểm tra kết nối** từ chỗ đó. Nếu hai bên không tìm được đường tới nhau thì đang thiếu [máy chủ chuyển tiếp](#kết-nối-thẳng-và-chuyển-tiếp).
- **Lunadesk không còn nhận server này.** Liên kết đã bị gỡ ở đó, hoặc server khác đã lấy địa chỉ. Bấm **Liên kết lại**.

## Các cổng cần mở

Chỉ cần khi bạn tự mở cổng.

| Cổng | Dùng cho |
|---|---|
| TCP 8443 | trang web qua HTTPS, và các máy tính |
| TCP 8090 | trang web không có HTTPS; không nên mở ra Internet |
| UDP 3478 | bộ chuyển tiếp có sẵn |
| UDP 49160–49260 | hình ảnh được chuyển tiếp |

Với máy chủ cloud không tự biết địa chỉ công khai của mình, hãy đặt `LUNARIS_TURN_PUBLIC_IP`: xem [các cài đặt của server](https://github.com/collyn/lunaris/blob/main/docs/server.md#environment-variables) (tiếng Anh).
