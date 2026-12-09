# relations-rollups-formulas Specification

## Purpose

**Đợt:** Beta

Quan hệ giữa các bảng dữ liệu, cột tổng hợp tính trên quan hệ đó, và cột công thức tính từ các
cột khác. Tương ứng dòng "Quan hệ giữa các bảng, cột tổng hợp, công thức".

## Requirements

### Requirement: Quan hệ hai chiều giữa các bảng

Hệ thống SHALL cho một hàng liên kết tới nhiều hàng ở bảng khác, và SHALL cập nhật cả hai phía
khi liên kết được thêm hoặc bỏ.

#### Scenario: Thêm liên kết
- **WHEN** người dùng liên kết hàng A ở bảng Dự án tới hàng B ở bảng Đầu việc
- **THEN** hàng B hiện liên kết ngược tới hàng A mà không cần thao tác thêm

#### Scenario: Xóa hàng ở một phía
- **WHEN** hàng B bị xóa
- **THEN** liên kết biến mất khỏi hàng A và cột tổng hợp trên hàng A được tính lại

### Requirement: Cột tổng hợp tính trên hàng liên kết

Hệ thống SHALL hỗ trợ cột tổng hợp tính đếm, tổng, nhỏ nhất và lớn nhất trên các hàng liên kết,
và SHALL tính lại khi dữ liệu nguồn đổi.

#### Scenario: Tổng đổi khi hàng liên kết đổi
- **GIVEN** cột tổng hợp đang tính tổng chi phí của các đầu việc liên kết
- **WHEN** chi phí của một đầu việc được sửa
- **THEN** giá trị cột tổng hợp phản ánh con số mới

#### Scenario: Không có hàng liên kết
- **WHEN** một hàng chưa liên kết tới hàng nào
- **THEN** cột đếm hiện 0 và cột tổng hợp còn lại hiện giá trị trống, không hiện lỗi

### Requirement: Cột công thức tính từ các cột khác

Hệ thống SHALL cho định nghĩa cột công thức tham chiếu tới các cột khác của cùng hàng, và SHALL
báo lỗi ngay tại chỗ khi công thức sai cú pháp hoặc sai kiểu.

#### Scenario: Công thức hợp lệ
- **WHEN** người dùng đặt công thức nhân số lượng với đơn giá
- **THEN** mỗi hàng hiện kết quả tính từ giá trị của chính hàng đó

#### Scenario: Công thức sai kiểu
- **WHEN** công thức cộng một cột chữ với một cột số
- **THEN** hệ thống báo lỗi khi lưu công thức và không tạo cột

### Requirement: Phát hiện tham chiếu vòng

Hệ thống MUST từ chối công thức hoặc cột tổng hợp tạo thành vòng tham chiếu, và MUST nêu chuỗi
tham chiếu gây ra vòng.

#### Scenario: Hai cột tham chiếu lẫn nhau
- **GIVEN** cột X đang tham chiếu cột Y
- **WHEN** người dùng sửa cột Y để tham chiếu cột X
- **THEN** hệ thống từ chối, nêu chuỗi X và Y, và cột Y giữ định nghĩa cũ

#### Scenario: Vòng qua nhiều bảng
- **WHEN** một cột tổng hợp tạo thành vòng đi qua ba bảng
- **THEN** hệ thống từ chối trước khi tính và nêu đủ chuỗi tham chiếu
