# Hỗ trợ nghiệp vụ hàng chẵn — v2.0.12

**Phát triển hệ thống - tamnv2 Pick Pack 1291**

Công cụ Windows x64 portable viết bằng Rust, giao diện Win32 native, WebView2 Runtime của Microsoft. Hoàn toàn phi lợi nhuận, không thu phí, không phải phần mềm WMS chính thức.

## Sử dụng
1. Thoát hoàn toàn bản cũ qua khay hệ thống. Tải `ho-tro-nghiep-vu-hang-chan.exe`, ghi đè EXE cũ hoặc đặt ở vị trí mong muốn rồi chạy. Dữ liệu local giữ nguyên khi dùng cùng tài khoản Windows. Mã SHA256 của EXE được công bố trong nội dung release. Không cần .NET hoặc quyền admin. Cần Microsoft Edge WebView2 Runtime (Evergreen) trên máy.
2. Bản phát hành chính thức đã tích hợp cấu hình HY1 trong EXE; không cần nạp JSON. Tài khoản, xác thực và phiên DPAPI tại máy giữ nguyên. Không chứa mật khẩu, token hay client secret trong EXE.
3. Mở trang đăng nhập WMS trên trình duyệt tích hợp; giữ phiên SSO còn hiệu lực. Sau đăng nhập, phần mềm tự mở bảng chọn máy in. Người dùng chọn máy in đúng rồi xác nhận SUPRA SẴN SÀNG. Quét SO và Enter. Kiểm tra SKU hoàn tất trước khi hiển thị xác nhận số kiện. Đơn 1 SKU/1 kiện tự in sau khi kiểm tra đầy đủ và không có SKU cảnh báo. Các trường hợp còn lại xác nhận số kiện; SKU cảnh báo luôn yêu cầu kiểm tra. Nếu sửa kiện phải kiểm tra số mới trên WMS.
4. Tập kết giữ phiên HY1 đã lưu; chỉ chủ động đăng xuất trong Cài đặt → Tài khoản tập kết. Nếu hệ thống thu hồi phiên, phải đăng nhập lại chủ động.
5. Dữ liệu mặc định giữ tại `%LOCALAPPDATA%\SupraAutoPackLe`: danh sách SKU, lịch sử in tem/sửa kiện, cài đặt và tài khoản/phiên tập kết DPAPI. Không xóa dữ liệu cũ. Cài đặt → Quản lý dữ liệu lưu trữ cho phép chuyển sang thư mục riêng trên ổ cố định NTFS. Sao lưu thư mục khi phần mềm đã đóng trước khi nâng cấp. Không chạy hai phiên bản đồng thời. Nếu quay lại v1.8.20 sau khi thay tài khoản trên v2, chủ động đăng xuất phiên trước.
6. Không recorder, ghi hình, nhật ký kỹ thuật, gửi telemetry hoặc tự cập nhật. Kết nối chỉ dùng cho WMS/WebView2 và API tập kết được cấp phép. Lịch sử nghiệp vụ và xuất Excel do người dùng chủ động quản lý. Không đưa dữ liệu nội bộ lên GitHub.
7. Nếu kết quả in/sửa/tập kết chưa chắc chắn, kiểm tra trực tiếp WMS và máy in trước khi mở khóa. Không tự gửi lại lệnh.

## Kiểm thử và giới hạn
CI kiểm tra Windows x64, dữ liệu giả lập, biên dịch, khởi động GUI, WebView2 và DOM fixtures từ v1.8.20. CI không xác nhận đăng nhập/tập kết WMS thực tế, máy in vật lý, độ tương đồng giao diện ở mọi DPI hoặc số RAM/CPU trên máy làm việc. Kiểm tra thực địa và benchmark là bước nghiệm thu riêng. Bản v1.8.20 vẫn có trên GitHub Releases để quay lại nếu cần, sau khi đóng v2 và xác minh mọi lệnh đang xử lý.

Nếu có bất kỳ vấn đề gì, xin liên hệ ngay người phát triển để xử lý.

## v2.0.1
Tab THÔNG TIN PHẦN MỀM ngoài cùng bên phải; tự khởi động và xóa dữ liệu WebView2 chuyển vào CÀI ĐẶT, bỏ nút thử lại thiết lập máy in. Giữ tab WMS khi sẵn sàng. Dừng in không hỏi lại, cảnh báo góc màn hình 5 giây; yêu cầu đang gửi chỉ có thể kết thúc khi WMS trả về, không gửi tiếp. Khi xử lý có thể dùng các tab, SKU, lịch sử và xuất báo cáo; thao tác xung đột cùng phiên WMS/HY1 phải chờ. Nếu sửa danh sách SKU giữa một đơn, dừng an toàn trước in và yêu cầu quét lại.

## v2.0.2
Cấu hình chỉ HY1, nhúng tại thời điểm build từ biến bảo mật CI `HY1_PROFILE_JSON`. Không đưa JSON gốc lên mã nguồn, không quét thư mục hoặc tạo file cấu hình khi chạy. Bản build kiểm thử không có cấu hình chỉ dùng kiểm thử giả lập; không đóng gói phát hành. Bản chính thức bắt buộc kiểm tra SHA256 và smoke profile không kết nối mạng trước khi phát hành. Nội dung nhúng trong EXE có thể được trích xuất, không phải cơ chế bảo mật bí mật xác thực.

## v2.0.3
Giao diện 5 tab; lịch sử ngay trong In tem chẵn, tài khoản và xác thực HY1 trong Cài đặt. Bỏ tiêu đề/mô tả SO thừa, footer căn phải, nhãn và ô nhập một dòng căn giữa theo font/DPI. Cảnh báo SKU thống nhất nền, mã SKU đậm chữ trắng trên đỏ. Giữ chức năng xuất Excel, mở thư mục, cơ chế xác nhận và bảo vệ nghiệp vụ. Không thay đổi dữ liệu local, API hoặc cấu hình HY1. CI không thay thế nghiệm thu WMS, máy in và độ khớp giao diện tại máy làm việc.

## v2.0.4
- Cảnh báo nổi bật mã SKU và tên sản phẩm. Sửa kiện dùng danh sách toàn bộ dòng SKU đã đọc và kiểm tra đủ trang của đúng SO. Người dùng chọn ít nhất một SKU ảnh hưởng hoặc tích Lý do khác và nhập 3–300 ký tự; có thể dùng đồng thời. Không tự chọn SKU, không sửa WMS trước khi xác nhận.
- Lưu SKU ảnh hưởng riêng, tương thích dữ liệu cũ. Excel bổ sung cột SKU ảnh hưởng và sheet Chi tiết SKU; không làm mất mã khi danh sách dài.
- Thông báo chỉ OK chuyển thành thông báo góc dưới phải màn hình, 5 giây, không chiếm focus. Hộp xác nhận có quyết định vẫn giữ nguyên; lỗi khởi tạo cửa sổ nghiêm trọng có fallback Windows nếu không tạo được thông báo.
- Icon Windows native và màu nút theo mục đích: xác nhận/lưu xanh lá, thao tác thường/xuất file xanh dương, sửa màu hổ phách, xóa/dừng đỏ, thoát/quay lại xám. Không bổ sung mạng, telemetry hoặc dữ liệu nhạy cảm.

## v2.0.5
- Lịch sử in tem và Excel lịch sử xếp thời điểm mới nhất trước; cùng thời điểm ưu tiên lượt ghi cuối. Dừng in tem đứng đầu, ẩn/hiện trình duyệt đứng kế, báo cáo sửa kiện cuối; nút mở khóa chỉ xuất hiện khi cần đối chiếu. Đổi tên Xuất Excel lịch sử; tăng cỡ và độ đậm tiêu đề.
- Mục Thông tin phần mềm có năm nhóm nội dung minh bạch, phi thương mại, bảo mật, lưu trữ, kết nối và giới hạn, hỗ trợ. Văn bản có thể cuộn và sao chép; không cam kết bảo mật tuyệt đối.
- Hộp xác nhận loại bỏ các dòng hướng dẫn lặp; bảng SKU cao theo số dòng, tối đa 8 dòng nhìn thấy cùng lúc, cuộn khi nhiều hơn. Vẫn giữ cảnh báo bắt buộc và chặn in nếu số kiện không hợp lệ.
- Nút X thu xuống khay hệ thống, bấm icon mở lại; chuột phải chọn Mở phần mềm hoặc Thoát. Không đăng xuất khi thu nhỏ; không thoát giữa nghiệp vụ hoặc khi phiên tập kết khởi tạo. Nếu Windows không tạo được biểu tượng khay, thu xuống taskbar và có lệnh Thoát dự phòng ở menu hệ thống. Bản build không thêm dịch vụ nền, không telemetry, giữ dữ liệu cũ.

## v2.0.6
- Mở lại cửa sổ đang chạy từ lần mở EXE tiếp theo; khóa dữ liệu giữ nguyên, không mở thêm phiên WMS.
- Chỉ xử lý loại đơn hàng xuất Chẵn, trạng thái Đã lưu trữ hàng sau đóng gói hoặc Đã lấy hàng (tập kết và xác minh trước khi đọc SKU). Chặn loại/trạng thái khác hoặc không xác minh được; kiểm tra lại trước sửa/in.
- Làm mờ trường tài khoản/xác thực khi đã kích hoạt và có phiên HY1 hợp lệ lưu tại máy; đăng xuất để chỉnh sửa. Giữ các thao tác xác nhận xóa.
- Rút gọn phần Cài đặt; tiêu đề bảng đậm, giảm vẽ lại control và tránh tải lại bảng khi chỉ chuyển tab. Dữ liệu được cập nhật sau nghiệp vụ, sửa danh sách hoặc đổi ngày lịch sử.
- Chưa xác minh WMS thật, máy in hoặc benchmark chuyển tab; nghiệm thu thực địa riêng.

## v2.0.7
- Khắc phục lỗi ô nhập SO vẫn khóa sau khi xác nhận SUPRA SẴN SÀNG. Đồng bộ trạng thái nút/ô nhập độc lập với bố cục tab, giữ tối ưu vẽ lại của v2.0.6.
- Nếu phiên HY1 đang khởi tạo, hiển thị rõ trạng thái chờ và tự mở ô SO khi hoàn tất; vẫn giữ khóa nghiệp vụ đang chạy, phiên WMS thay đổi và lệnh chưa xác minh.
- Bổ sung kiểm thử Win32 mở/khóa SO, giữ trạng thái khi đổi tab và khóa an toàn. Kiểm thử WMS/máy in thực tế vẫn riêng.

## v2.0.8
- Khởi động từ trang đăng nhập auth-supra; không xóa cookie/phiên WebView2 khi mở bình thường. Sau khi nhận diện WMS đã xác thực, mở Thiết lập máy in và dừng tại bảng CHỌN MÁY IN; không tự chọn/lưu/in. Nếu không mở được, thông báo để thao tác trực tiếp.
- Giao diện Tự động (06:00–18:00 sáng; 18:00–06:00 tối theo giờ máy), Luôn sáng, Luôn tối; lưu cài đặt tại máy. Chỉ đổi màu UI native, không tải lại WMS hoặc dữ liệu nghiệp vụ. WMS và một số điều khiển hệ thống do Windows quản lý có thể giữ màu riêng.
- Bảng lịch sử và SKU tối dịu: nền xanh than, chữ xám sáng, tiêu đề đậm nền tối, hàng xen nhẹ, bỏ lưới sáng; giữ chọn hàng, cuộn, sửa SKU và cảnh báo nghiệp vụ. Cải thiện nhãn tab thông tin và ô ngày ở trạng thái không nhập.
- Kiểm thử CI không thay thế nghiệm thu SSO, mở hộp thoại thật, in tem và giao diện trên Windows thực tế.

## v2.0.9
- Áp dụng cùng bảng màu sáng/tối cho bảng tích chọn SKU ảnh hưởng trong hộp thoại sửa kiện, giữ checkbox và khả năng chọn nhiều dòng. Kiểm thử native chuyển giao diện và giữ trạng thái chọn.
- Chỉ phát hành một EXE Windows x64 trực tiếp; không ZIP, README, shortcut hoặc Cargo.lock đính kèm. SHA256 vẫn được xác minh trước phát hành và công bố trong ghi chú release.
- Không đổi thư mục hoặc định dạng dữ liệu, không xóa hồ sơ WMS hay HY1. Thoát bản cũ trước khi ghi đè EXE; phiên còn hiệu lực phụ thuộc hệ thống.

## v2.0.10
- Cài đặt → Quản lý dữ liệu lưu trữ: xem đường dẫn hiện tại, dung lượng trống ổ đĩa, mở thư mục dữ liệu, số file và kích thước logic của tám nhóm dữ liệu. Chỉ quét metadata theo yêu cầu, trên luồng ưu tiên thấp, không quét lúc khởi động hoặc đang in. Hiển thị thời điểm kết quả gần nhất, đánh dấu kết quả thiếu nếu có mục không đọc được.
- Chọn thư mục cha trên ổ cố định NTFS để tạo thư mục riêng SupraAutoPackLe, hoặc quay về mặc định. Chỉ thực hiện khi không có nghiệp vụ/khởi tạo HY1 và không có lượt chưa xác minh. Đóng WebView2, chờ tiến trình thoát, sao chép từng file theo luồng, đối chiếu SHA256, số lượng, kích thước và metadata nguồn. Không đụng dữ liệu nguồn; nếu đích là bản dự phòng được quản lý từ lần chuyển trước, lưu trữ bản đó bằng tên khác, không hợp nhất. Không chấp nhận ổ mạng, USB, junction hoặc đích đã có dữ liệu không thuộc danh sách dự phòng. Thư mục mới chỉ cho tài khoản Windows hiện tại và SYSTEM truy cập theo DACL.
- Chỉ cập nhật vị trí cố định trong LocalAppData sau khi xác minh, sau đó tự khởi động lại. Nếu lỗi, không tự xóa nguồn, giữ vị trí cũ; nếu vị trí đã chuyển không truy cập được thì báo lỗi thay vì tạo dữ liệu rỗng. Không tự xóa các bản dự phòng, chúng vẫn chiếm dung lượng ổ cũ; người dùng có thể quản lý thủ công sau khi xác nhận dữ liệu và chính sách lưu trữ. Không chạy các bản cũ song song; v1.x/2.0.9 không hiểu đường dẫn mới. Cookie WebView2 có thể phải đăng nhập lại. Chưa nghiệm thu trên WMS thực tế hoặc đo CPU/RAM tại máy người dùng.

## v2.0.11
- Phân biệt lỗi nghiệp vụ, lỗi quyền/phiên và kết quả chưa xác minh; thông báo bước lỗi và mã đã nhận diện. Đối chiếu Job khi phản hồi khởi tạo không rõ, không gửi lại lệnh khởi tạo.
- Đọc lại đúng SO sau phản hồi tập kết không rõ; chỉ tiếp tục quy trình in khi WMS xác minh trạng thái hợp lệ. Giữ dấu chống gửi trùng và dừng khi lỗi nghiệp vụ hoặc quyền truy cập. Không thay đổi cấu hình HY1, dữ liệu hoặc phiên lưu tại máy.
- Nghiệm thu WMS thực tế và máy in cần thực hiện riêng; kiểm thử mock không thay thế nghiệm thu hiện trường.

## v2.0.12 — Candidate
- Chia tuần tự tối đa 100 tem/lượt, đối chiếu đúng SO, tổng và phạm vi trước mỗi lần click. Lưu thời gian từng lượt sau xác nhận UI đóng hộp thoại, số tem, tổng kiện, số lượt và phạm vi. Dấu tiến độ lưu local trong PrintHistory/progress; lượt chưa rõ kết quả không tự phát lại. Xác minh thủ công trước tiếp tục/in lại; lịch sử cũ giữ nguyên, không suy diễn phạm vi cũ.
- Trình duyệt WMS hiển thị trong lúc nghiệp vụ chạy, cho phép đổi tab quan sát và ẩn/hiện; khóa tương tác qua cửa sổ cha Win32, không che nội dung. Khóa thủ công độc lập với khóa nghiệp vụ và lưu local. Không tạo phiên trình duyệt phụ.
- Tín hiệu xác nhận hiện có chỉ là click và hộp thoại đóng, không phải xác nhận máy in vật lý hoặc biên nhận từ WMS. Phải nghiệm thu trực tiếp giới hạn 100 và hành vi phản hồi WMS, khóa WebView2 ở máy Windows thực tế.
