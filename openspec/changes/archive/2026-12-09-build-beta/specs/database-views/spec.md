# Spec Delta

## Purpose

**Đợt:** Beta

Bổ sung chế độ xem lịch, thư viện và dòng thời gian cho bảng dữ liệu đã có từ đợt MVP.
Tương ứng dòng "Nhiều chế độ xem" của bảng tính năng và phần "lịch, thư viện, dòng thời gian (Beta)" của bảng đối chiếu.

## ADDED Requirements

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
