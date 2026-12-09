# views Specification

## Purpose

**Đợt:** MVP cho bảng, kanban và danh sách; Beta cho lịch, thư viện và dòng thời gian

Nhiều chế độ xem khác nhau trên cùng một tập dữ liệu, mỗi chế độ giữ cấu hình riêng mà không
nhân bản dữ liệu. Tương ứng dòng "Nhiều chế độ xem" của bảng tính năng.

## Requirements

### Requirement: Các chế độ xem dùng chung một nguồn dữ liệu

Hệ thống SHALL hỗ trợ tối thiểu các chế độ xem bảng, kanban và danh sách trên cùng một tập dữ
liệu, và MUST không nhân bản dữ liệu cho từng chế độ.

#### Scenario: Sửa ở chế độ này thấy ở chế độ kia
- **WHEN** người dùng sửa một ô ở chế độ bảng rồi chuyển sang chế độ kanban
- **THEN** giá trị mới hiện ngay ở chế độ kanban

#### Scenario: Thêm hàng ở một chế độ
- **WHEN** người dùng thêm một hàng ở chế độ kanban
- **THEN** hàng đó xuất hiện ở mọi chế độ xem khác của cùng bảng

### Requirement: Cấu hình riêng theo từng chế độ xem

Hệ thống SHALL lưu riêng cho mỗi chế độ xem phần cấu hình hiển thị của nó, gồm cột nào hiện,
thứ tự cột, và trường dùng để xếp nhóm hoặc đặt lên lịch.

#### Scenario: Ẩn cột ở một chế độ
- **WHEN** người dùng ẩn một cột ở chế độ bảng
- **THEN** cột đó vẫn hiện ở các chế độ xem khác

#### Scenario: Chế độ kanban cần trường xếp nhóm
- **WHEN** người dùng chuyển sang chế độ kanban mà chưa chọn trường xếp nhóm
- **THEN** hệ thống yêu cầu chọn một trường phù hợp trước khi hiện bảng

### Requirement: Kéo thả ở chế độ xem ghi vào dữ liệu

Hệ thống SHALL đổi giá trị trường tương ứng khi người dùng kéo một mục sang nhóm hoặc ngày khác
trong một chế độ xem.

#### Scenario: Kéo thẻ sang cột kanban khác
- **WHEN** người dùng kéo một thẻ sang cột kanban khác
- **THEN** trường dùng để xếp nhóm của hàng đó đổi theo và thay đổi thấy được ở mọi chế độ xem

### Requirement: Chế độ xem lịch, thư viện và dòng thời gian

Hệ thống SHALL bổ sung các chế độ xem lịch, thư viện và dòng thời gian trên cùng nguồn dữ liệu
với các chế độ đã có, và MUST không nhân bản dữ liệu cho từng chế độ.

#### Scenario: Thêm hàng ở chế độ lịch
- **WHEN** người dùng thêm một hàng ở chế độ lịch
- **THEN** hàng đó xuất hiện ở mọi chế độ xem khác của cùng bảng

#### Scenario: Dòng thời gian cần trường ngày đầu và ngày cuối
- **WHEN** người dùng chuyển sang chế độ dòng thời gian mà bảng chưa có đủ trường ngày đầu và ngày cuối
- **THEN** hệ thống yêu cầu chọn hai trường ngày trước khi hiện

#### Scenario: Thư viện hiện ảnh đại diện của hàng
- **WHEN** người dùng chuyển sang chế độ thư viện và chọn một cột ảnh làm ảnh đại diện
- **THEN** mỗi hàng hiện thành một thẻ mang ảnh của cột đó

### Requirement: Kéo thả trên lịch và dòng thời gian

Hệ thống SHALL đổi trường ngày tương ứng khi người dùng kéo một mục sang ngày khác trên lịch
hoặc đổi khoảng thời gian trên dòng thời gian.

#### Scenario: Kéo mục sang ngày khác trên lịch
- **WHEN** người dùng kéo một mục sang ngày khác trên lịch
- **THEN** trường ngày của hàng đó đổi sang ngày mới

#### Scenario: Kéo dài một thanh trên dòng thời gian
- **WHEN** người dùng kéo dài thanh của một mục trên dòng thời gian
- **THEN** trường ngày cuối của hàng đó đổi theo
