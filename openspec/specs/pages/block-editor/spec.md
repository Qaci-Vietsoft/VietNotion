# block-editor Specification

## Purpose

**Đợt:** MVP

Nội dung trang là một chuỗi khối có định danh riêng, mỗi khối là một đoạn văn, bảng, ảnh hoặc
loại nội dung khác. Tương ứng dòng "Soạn thảo theo khối".

## Requirements

### Requirement: Tài liệu là chuỗi khối có định danh

Hệ thống SHALL lưu nội dung trang thành một chuỗi khối có thứ tự, mỗi khối có định danh bền
vững không đổi khi khối di chuyển hoặc khi nội dung khối thay đổi.

#### Scenario: Định danh bền khi di chuyển
- **WHEN** người dùng chuyển một khối lên vị trí khác trong trang
- **THEN** định danh của khối không đổi và mọi tham chiếu tới khối đó vẫn trỏ đúng

#### Scenario: Thứ tự ổn định khi hai người cùng chèn
- **GIVEN** hai người cùng chèn một khối mới vào cùng một vị trí
- **WHEN** cả hai thay đổi được áp dụng
- **THEN** cả hai khối đều tồn tại, thứ tự giống nhau ở mọi máy, và không khối nào bị mất

### Requirement: Kiểu khối

Hệ thống SHALL hỗ trợ tối thiểu các kiểu khối: đoạn văn, tiêu đề, danh sách gạch đầu dòng,
danh sách số, việc cần làm, trích dẫn, mã, đường kẻ ngang, ảnh, bảng, khối gấp mở (toggle)
và khối nhấn mạnh (callout).

#### Scenario: Đổi kiểu khối giữ nội dung chữ
- **WHEN** người dùng đổi một khối đoạn văn có chữ thành khối trích dẫn
- **THEN** chữ trong khối được giữ nguyên và khối hiện theo kiểu mới

#### Scenario: Gấp và mở khối toggle
- **WHEN** người dùng gấp một khối toggle đang chứa ba khối con
- **THEN** ba khối con được ẩn, nội dung không bị xóa, và trạng thái gấp được giữ cho lần mở trang sau

#### Scenario: Đổi mức nhấn mạnh của callout
- **WHEN** người dùng đổi một khối callout từ mức ghi chú sang mức cảnh báo
- **THEN** khối đổi màu nền và biểu tượng, chữ bên trong giữ nguyên

#### Scenario: Đánh dấu việc cần làm
- **WHEN** người dùng đánh dấu một khối việc cần làm là đã xong
- **THEN** trạng thái đã xong được lưu và thấy được ở lần mở trang sau

### Requirement: Tệp đính kèm lưu ngoài nội dung trang

Hệ thống SHALL lưu tệp và ảnh ở kho tệp riêng, và trong nội dung trang SHALL chỉ giữ tham chiếu
tới tệp, không giữ dữ liệu tệp.

#### Scenario: Chèn ảnh
- **WHEN** người dùng chèn một ảnh 5 MB vào trang
- **THEN** ảnh được lưu ở kho tệp và nội dung trang chỉ chứa tham chiếu tới ảnh đó

#### Scenario: Xem ảnh khi không có quyền xem trang
- **GIVEN** một người không có quyền xem trang chứa ảnh
- **WHEN** người đó mở trực tiếp tham chiếu tới ảnh
- **THEN** hệ thống từ chối và không trả về dữ liệu ảnh

### Requirement: Giới hạn kích thước tệp được nêu trước

Hệ thống SHALL từ chối tệp vượt giới hạn đã công bố và SHALL báo giới hạn đó cho người dùng
trước khi tải lên thay vì để thao tác thất bại giữa chừng.

#### Scenario: Tệp quá lớn
- **WHEN** người dùng chọn một tệp lớn hơn giới hạn
- **THEN** hệ thống từ chối ngay, nêu giới hạn, và không tải tệp lên
