# column-autofill Specification

## Purpose

**Đợt:** Beta

Dùng mô hình ngôn ngữ điền giá trị cho một cột của bảng dữ liệu, có xem trước và không đè lên
công sức người dùng. Tương ứng dòng "Tự điền cột bảng dữ liệu".

## Requirements

### Requirement: Điền cột theo yêu cầu của người dùng

Hệ thống SHALL cho người dùng mô tả cách điền một cột và SHALL sinh giá trị cho các hàng được chọn.

#### Scenario: Điền cột phân loại
- **WHEN** người dùng yêu cầu phân loại mỗi hàng thành một trong ba nhóm dựa trên cột mô tả
- **THEN** mỗi hàng được chọn nhận một giá trị thuộc ba nhóm đó

### Requirement: Kết quả ép đúng kiểu cột

Hệ thống MUST ép kết quả của mô hình về đúng kiểu của cột đích, và MUST bỏ giá trị không ép
được thay vì ghi dữ liệu sai kiểu.

#### Scenario: Cột kiểu chọn một
- **WHEN** mô hình trả về một giá trị không nằm trong danh sách lựa chọn của cột
- **THEN** ô đó được bỏ trống và báo là không điền được, các ô khác vẫn điền bình thường

#### Scenario: Cột kiểu ngày
- **WHEN** mô hình trả về ngày ở dạng chữ
- **THEN** hệ thống chuyển về đúng kiểu ngày, hoặc bỏ ô đó nếu không chuyển được

### Requirement: Xem trước rồi mới ghi

Hệ thống MUST hiện toàn bộ giá trị đề xuất cho người dùng xem trước, và MUST chỉ ghi sau khi
người dùng chấp nhận.

#### Scenario: Hủy ở bước xem trước
- **WHEN** người dùng hủy ở bước xem trước
- **THEN** không ô nào bị thay đổi

#### Scenario: Chấp nhận một phần
- **WHEN** người dùng bỏ chọn một số hàng ở bước xem trước rồi chấp nhận
- **THEN** chỉ các hàng còn được chọn bị ghi

### Requirement: Không đè lên ô người dùng đã sửa

Hệ thống MUST không ghi đè ô đang có giá trị do người dùng nhập, trừ khi người dùng chọn rõ là
cho phép ghi đè.

#### Scenario: Ô đã có giá trị người nhập
- **WHEN** người dùng chạy tự điền trên cột có sẵn vài ô do người nhập
- **THEN** các ô đó giữ nguyên và được đánh dấu là đã bỏ qua

### Requirement: Che định danh trước khi gửi

Hệ thống MUST đưa nội dung hàng qua lớp che định danh trước khi gửi tới mô hình.

#### Scenario: Hàng chứa thông tin cá nhân
- **WHEN** các hàng chứa tên và số điện thoại khách hàng
- **THEN** văn bản rời hệ thống không chứa hai thứ đó

### Requirement: Chịu phân quyền của bảng

Hệ thống MUST chỉ cho người có quyền sửa bảng chạy tự điền, và MUST chỉ đọc các hàng người đó
có quyền xem.

#### Scenario: Người chỉ có quyền xem
- **WHEN** người chỉ có quyền xem cố chạy tự điền
- **THEN** hệ thống từ chối
