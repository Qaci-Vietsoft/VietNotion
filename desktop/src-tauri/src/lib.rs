//! Vỏ ứng dụng máy tính: mở cửa sổ gốc tới bản VietNotion trên mạng.
//!
//! Toàn bộ logic nằm ở máy chủ và giao diện web; vỏ này không có lệnh nào cho trang gọi vào
//! (không có `invoke` handler, `capabilities` rỗng) nên trang từ xa không chạm được vào máy.

pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("không mở được cửa sổ VietNotion");
}
