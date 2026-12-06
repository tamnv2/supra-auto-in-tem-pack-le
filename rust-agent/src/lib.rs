//! Rust native even-only desktop agent.
pub mod workflow;
pub mod store;
pub mod storage;
pub const PRODUCT_NAME: &str = "Hỗ trợ nghiệp vụ hàng chẵn";
pub const CREDIT: &str = "Phát triển hệ thống - tamnv2 Pick Pack 1291";
pub const ABOUT: &str = "Công cụ độc lập, phi lợi nhuận, chỉ hỗ trợ nghiệp vụ hàng chẵn; không thu phí, không ghi hình, không thu thập nhật ký kỹ thuật, không tự gửi dữ liệu về người phát triển. Lịch sử in tem và sửa kiện lưu tại máy theo nghiệp vụ; WebView2 và kết nối tập kết HY1 cần mạng WMS. Tài khoản tập kết được cung cấp chủ động và bảo vệ tại máy. Không phải phần mềm chính thức của nhà cung cấp WMS. Nếu có bất kỳ vấn đề gì, xin liên hệ ngay người phát triển để xử lý.";
pub const WMS_PRINT_JS: &str = include_str!("../wms/print.js");
pub const WMS_SKU_JS: &str = include_str!("../wms/sku.js");
pub const WMS_CORRECTION_JS: &str = include_str!("../wms/correction.js");
pub const WMS_PRINTER_JS: &str = include_str!("../wms/printer.js");

pub mod excel;
#[cfg(windows)]
pub mod protected;

#[cfg(windows)]
pub mod session;

#[cfg(windows)]
pub mod gather;

#[cfg(windows)]
pub mod browser;

#[cfg(windows)]
pub mod engine;

#[cfg(windows)]
pub mod printer;

#[cfg(windows)]
pub mod native;

#[cfg(windows)]
pub mod app;
