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

### Requirement: Viết tay nằm chung trong bảng vẽ

Hệ thống SHALL gộp viết tay vào khối "Bảng vẽ tự do": gõ `/viet tay` hoặc `/ve` đều chèn khối bảng vẽ, mở toàn màn hình với bút, hình, mũi tên, chữ và ảnh. Khối viết tay cũ SHALL vẫn mở được và SHALL chuyển được sang bảng vẽ mà giữ nguyên các nét.

#### Scenario: Chuyển khung viết tay cũ
- **WHEN** người dùng bấm "Chuyển sang bảng vẽ" trên khối viết tay cũ
- **THEN** khối trở thành bảng vẽ, mọi nét giữ vị trí, màu và chú thích

### Requirement: Chế độ bút

Hệ thống SHALL có chế độ bút trong bảng vẽ: khi bật, chỉ bút cảm ứng vẽ, ngón tay chỉ cuộn và thu phóng.

#### Scenario: Chạm lòng bàn tay khi viết
- **WHEN** chế độ bút bật và lòng bàn tay chạm vào màn hình
- **THEN** không có nét nào được thêm

### Requirement: Ảnh trong bảng vẽ chỉ là tham chiếu tệp của trang

Hệ thống MUST lưu ảnh của bảng vẽ ở kho tệp của trang và chỉ giữ tham chiếu `/api/attachments/<id>`; máy chủ SHALL bỏ ảnh có địa chỉ ngoài, `data:` hoặc không có tham chiếu hợp lệ, và giữ tối đa 20 ảnh mỗi khối.

#### Scenario: Ảnh có địa chỉ bên ngoài
- **WHEN** khối bảng vẽ được lưu với một ảnh trỏ tới địa chỉ ngoài
- **THEN** ảnh đó bị bỏ và mở trang không tải gì từ nơi khác
