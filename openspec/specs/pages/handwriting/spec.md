# handwriting Specification

## Purpose

**Đợt:** GA

Khung riêng trong trang để viết tay bằng bút cảm ứng, lưu theo nét chứ không lưu ảnh. Tương ứng
dòng "Khung riêng cho chữ viết tay", đối chiếu với tab Draw của OneNote.

## Requirements

### Requirement: Khối viết tay lưu theo nét

Hệ thống SHALL hỗ trợ khối viết tay nhận nét vẽ từ bút cảm ứng hoặc chuột, và SHALL lưu từng
nét dưới dạng dãy điểm kèm màu và độ dày, chứ không lưu ảnh đã dựng.

#### Scenario: Xóa một nét đã vẽ
- **WHEN** người dùng chọn công cụ tẩy và chạm vào một nét
- **THEN** đúng nét đó bị xóa, các nét khác trong khối giữ nguyên

#### Scenario: Mở lại trang trên máy khác
- **WHEN** người dùng mở trang có khối viết tay trên một máy khác
- **THEN** mọi nét hiện đúng vị trí, màu và độ dày như lúc vẽ

### Requirement: Bút và bút dạ quang

Hệ thống SHALL cung cấp ít nhất hai công cụ vẽ là bút và bút dạ quang, trong đó nét bút dạ
quang SHALL hiện mờ phía sau chữ đã có.

#### Scenario: Tô dạ quang lên chữ
- **WHEN** người dùng tô bút dạ quang đè lên một dòng chữ
- **THEN** chữ vẫn đọc được qua lớp tô

### Requirement: Khối viết tay không chặn thao tác cuộn trang

Hệ thống MUST cho phép cuộn trang khi người dùng vuốt bằng ngón tay trên khối viết tay, và chỉ
nhận nét vẽ từ bút hoặc khi công cụ vẽ đang bật.

#### Scenario: Vuốt ngón tay trên khối viết tay
- **WHEN** người dùng vuốt ngón tay trên khối viết tay mà không bật công cụ vẽ
- **THEN** trang cuộn và không có nét nào được thêm
