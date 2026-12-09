# Design

## Context

Đợt GA chồng lên bản nền do `build-beta` để lại. Điểm chung của ba tính năng nội dung mới là
chúng sinh ra chữ từ nguồn không phải chữ.

## Goals / Non-Goals

Mục tiêu: chữ sinh ra từ tiếng nói, nét viết tay và ảnh phải đi vào đúng chỗ như chữ gõ tay,
tức cùng chỉ mục tìm kiếm và cùng lớp che định danh.

Không làm: tự huấn luyện mô hình gỡ băng hay mô hình đọc chữ trong ảnh.

## Decisions

### Chữ sinh tự động đi chung đường với chữ gõ tay

Chữ gỡ băng và chữ đọc từ ảnh vào cùng chỉ mục tìm kiếm, chịu cùng hàm kiểm quyền, và đi qua
cùng lớp che định danh trước khi tới mô hình ngôn ngữ.

Lý do: nếu tách đường riêng thì mỗi lần sửa luật phân quyền hay luật che định danh phải sửa hai
chỗ, và chỗ ít người để ý sẽ là chỗ thủng. Một bản ghi âm họp thường chứa nhiều định danh hơn
một trang gõ tay, nên đây là chỗ không được phép có ngoại lệ.

### Chữ viết tay lưu theo nét, không lưu ảnh

Khối viết tay lưu từng nét thành dãy điểm kèm màu và độ dày.

Lý do: lưu ảnh thì không tẩy được một nét riêng, không đổi được màu sau khi vẽ, và không mở
đường cho việc chuyển nét thành chữ về sau. Đổi lại dữ liệu nét nặng hơn ảnh nén.

### Nội dung lấy từ web là dữ liệu không tin cậy

Web clipper lọc bỏ mã kịch bản và khung nhúng trước khi lưu, và tải ảnh về kho tệp của không
gian thay vì giữ liên kết tới máy chủ gốc.

Lý do: giữ nguyên HTML gốc là mở đường chạy mã lạ trong trang của người dùng; giữ liên kết ảnh
thì trang lưu sẽ hỏng khi địa chỉ gốc chết.

## Risks / Trade-offs

Gỡ băng tiếng Việt sai dấu sẽ làm tìm kiếm trượt. Giảm rủi ro bằng cách đo trên bộ mẫu tiếng
Việt có nhãn trước khi mở cho người dùng, và vẫn giữ bản ghi để nghe lại.

## Migration Plan

Dữ liệu từ hai đợt trước giữ nguyên. Ảnh đã tải lên từ trước được đọc chữ dần ở tiến trình nền.

## Open Questions

Mô hình gỡ băng và mô hình đọc chữ trong ảnh chạy tại chỗ hay gọi dịch vụ ngoài, quyết định sau
khi cân chất lượng tiếng Việt với yêu cầu không gửi dữ liệu ra ngoài.
