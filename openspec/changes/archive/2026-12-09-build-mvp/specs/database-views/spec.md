# Spec Delta

## Purpose

**Đợt:** MVP

Nhiều chế độ xem khác nhau trên cùng một tập dữ liệu, mỗi chế độ giữ cấu hình riêng mà không
nhân bản dữ liệu. Đợt này làm bảng, kanban và danh sách. Tương ứng dòng "Nhiều chế độ xem" của bảng tính năng.

## ADDED Requirements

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
