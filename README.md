# Hỗ trợ nghiệp vụ hàng chẵn — v2.0.1

**Phát triển hệ thống - tamnv2 Pick Pack 1291**

Công cụ Windows x64 portable viết bằng Rust, giao diện Win32 native, WebView2 Runtime của Microsoft. Hoàn toàn phi lợi nhuận, không thu phí, không phải phần mềm WMS chính thức.

## Sử dụng
1. Thoát bản cũ trước khi mở bản mới. Giải nén toàn bộ ZIP vào thư mục riêng, chạy `ho-tro-nghiep-vu-hang-chan.exe`. Không cần .NET hoặc quyền admin. Cần Microsoft Edge WebView2 Runtime (Evergreen) trên máy.
2. Nếu máy đã có tập kết HY1 trên v1.8.20, chương trình tìm cấu hình đúng phiên bản ở thư mục dữ liệu, cạnh EXE và các thư mục cùng cấp; nếu chưa có, vào TÀI KHOẢN TẬP KẾT > NẠP CẤU HÌNH HY1 để chọn file `gather-profile.json` từ bản cũ. Cấu hình được kiểm tra hash và lưu riêng tại máy. File này không có trong bản public. Không chia sẻ cấu hình/tài khoản.
3. Đăng nhập WMS trên trình duyệt tích hợp, chọn máy in đúng rồi xác nhận SUPRA SẴN SÀNG. Quét SO và Enter. Kiểm tra SKU hoàn tất trước khi hiển thị xác nhận số kiện. Đơn 1 SKU/1 kiện tự in sau khi kiểm tra đầy đủ và không có SKU cảnh báo. Các trường hợp còn lại xác nhận số kiện; SKU cảnh báo luôn yêu cầu kiểm tra. Nếu sửa kiện phải kiểm tra số mới trên WMS.
4. Tập kết giữ phiên HY1 đã lưu; chỉ chủ động đăng xuất ở tab Tài khoản tập kết. Nếu hệ thống thu hồi phiên, phải đăng nhập lại chủ động.
5. Dữ liệu giữ tại `%LOCALAPPDATA%\SupraAutoPackLe`: danh sách SKU, lịch sử in tem/sửa kiện, cài đặt và tài khoản/phiên tập kết DPAPI. Không xóa dữ liệu cũ. Sao lưu thư mục khi phần mềm đã đóng trước khi nâng cấp. Không chạy hai phiên bản đồng thời. Nếu quay lại v1.8.20 sau khi thay tài khoản trên v2, chủ động đăng xuất phiên trước.
6. Không recorder, ghi hình, nhật ký kỹ thuật, gửi telemetry hoặc tự cập nhật. Kết nối chỉ dùng cho WMS/WebView2 và API tập kết được cấp phép. Lịch sử nghiệp vụ và xuất Excel do người dùng chủ động quản lý. Không đưa dữ liệu nội bộ lên GitHub.
7. Nếu kết quả in/sửa/tập kết chưa chắc chắn, kiểm tra trực tiếp WMS và máy in trước khi mở khóa. Không tự gửi lại lệnh.

## Kiểm thử và giới hạn
CI kiểm tra Windows x64, dữ liệu giả lập, biên dịch, khởi động GUI, WebView2 và DOM fixtures từ v1.8.20. CI không xác nhận đăng nhập/tập kết WMS thực tế, máy in vật lý, độ tương đồng giao diện ở mọi DPI hoặc số RAM/CPU trên máy làm việc. Kiểm tra thực địa và benchmark là bước nghiệm thu riêng. Bản v1.8.20 vẫn có trên GitHub Releases để quay lại nếu cần, sau khi đóng v2 và xác minh mọi lệnh đang xử lý.

Nếu có bất kỳ vấn đề gì, xin liên hệ ngay người phát triển để xử lý.

## v2.0.1
Tab THÔNG TIN PHẦN MỀM ngoài cùng bên phải; tự khởi động và xóa dữ liệu WebView2 chuyển vào CÀI ĐẶT, bỏ nút thử lại thiết lập máy in. Giữ tab WMS khi sẵn sàng. Dừng in không hỏi lại, cảnh báo góc màn hình 5 giây; yêu cầu đang gửi chỉ có thể kết thúc khi WMS trả về, không gửi tiếp. Khi xử lý có thể dùng các tab, SKU, lịch sử và xuất báo cáo; thao tác xung đột cùng phiên WMS/HY1 phải chờ. Nếu sửa danh sách SKU giữa một đơn, dừng an toàn trước in và yêu cầu quét lại.
