# tables Specification

## Purpose

**Đợt:** MVP

Bảng dữ liệu trong đó mỗi hàng là một trang và mỗi cột có kiểu dữ liệu được kiểm tra.
Tương ứng dòng "Bảng dữ liệu với kiểu cột".

## Requirements

### Requirement: Mỗi hàng là một trang

Hệ thống SHALL coi mỗi hàng của bảng dữ liệu là một trang đầy đủ, mở được và có nội dung khối
riêng như mọi trang khác.

#### Scenario: Mở một hàng
- **WHEN** người dùng mở một hàng của bảng dữ liệu
- **THEN** hàng mở ra như một trang có nội dung khối soạn thảo được

#### Scenario: Xóa hàng
- **WHEN** người dùng xóa một hàng
- **THEN** trang tương ứng vào thùng rác và khôi phục lại được cùng giá trị các cột

### Requirement: Kiểu cột được kiểm tra ở server

Hệ thống MUST kiểm tra giá trị ghi vào mỗi cột đúng kiểu đã khai báo ở phía server, và MUST từ
chối giá trị sai kiểu kể cả khi yêu cầu không đến từ giao diện của hệ thống.

#### Scenario: Ghi sai kiểu qua API
- **WHEN** một yêu cầu ghi chữ vào cột kiểu số
- **THEN** hệ thống từ chối, nêu cột và kiểu mong đợi, và không ghi gì

#### Scenario: Ô để trống
- **WHEN** người dùng để trống một ô không bắt buộc
- **THEN** hệ thống chấp nhận và phân biệt được ô trống với giá trị không

### Requirement: Báo trước giá trị sẽ mất khi đổi kiểu cột

Hệ thống SHALL liệt kê những giá trị không chuyển được sang kiểu mới trước khi đổi kiểu cột, và
SHALL chỉ đổi sau khi người dùng xác nhận.

#### Scenario: Đổi cột chữ sang số
- **GIVEN** cột chữ có 3 ô không chuyển được thành số
- **WHEN** người dùng đổi kiểu cột sang số
- **THEN** hệ thống liệt kê 3 ô đó và chờ xác nhận trước khi đổi

#### Scenario: Hủy việc đổi kiểu
- **WHEN** người dùng hủy ở bước xác nhận
- **THEN** kiểu cột và mọi giá trị giữ nguyên như trước

### Requirement: Xóa cột cần xác nhận khi có dữ liệu

Hệ thống SHALL cho biết số ô đang có giá trị và SHALL chờ xác nhận trước khi xóa một cột.

#### Scenario: Xóa cột đang có dữ liệu
- **WHEN** người dùng xóa một cột có 12 ô đang có giá trị
- **THEN** hệ thống báo sẽ mất 12 giá trị và chỉ xóa sau khi người dùng xác nhận
