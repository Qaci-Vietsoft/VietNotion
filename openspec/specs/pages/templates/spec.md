# templates Specification

## Purpose

**Đợt:** MVP

Đánh dấu một cây trang làm mẫu và tạo trang mới từ mẫu đó, có điền sẵn ngày và người tạo.
Tương ứng dòng "Mẫu trang".

## Requirements

### Requirement: Đánh dấu cây trang làm mẫu

Hệ thống SHALL cho phép đánh dấu một trang và cả cây con của nó là mẫu, và SHALL cho bỏ đánh
dấu mà không ảnh hưởng tới các trang đã tạo từ mẫu đó.

#### Scenario: Bỏ đánh dấu mẫu
- **GIVEN** đã có 5 trang được tạo từ một mẫu
- **WHEN** người dùng bỏ đánh dấu mẫu của cây đó
- **THEN** 5 trang đã tạo vẫn nguyên vẹn và chỉ mẫu biến mất khỏi danh sách chọn mẫu

### Requirement: Tạo trang từ mẫu sao chép cả cây

Hệ thống SHALL sao chép toàn bộ cây của mẫu với định danh mới cho mọi trang và mọi khối khi tạo
trang từ mẫu.

#### Scenario: Mẫu có nhiều cấp
- **WHEN** người dùng tạo trang từ một mẫu gồm trang gốc và 3 cấp trang con
- **THEN** toàn bộ cấu trúc được sao chép, mọi trang và khối mang định danh mới, không trùng với bản mẫu

#### Scenario: Sửa trang tạo từ mẫu không đụng tới mẫu
- **WHEN** người dùng sửa nội dung một trang vừa tạo từ mẫu
- **THEN** nội dung của mẫu không đổi

### Requirement: Điền sẵn ngày và người tạo

Hệ thống SHALL thay các chỗ đánh dấu trong mẫu bằng ngày tạo và người tạo tại thời điểm tạo trang.

#### Scenario: Mẫu có chỗ đánh dấu
- **WHEN** người dùng tạo trang từ mẫu có chỗ đánh dấu ngày và người tạo
- **THEN** trang mới hiện ngày hôm đó và tên người vừa tạo, không còn chỗ đánh dấu

### Requirement: Chỉ sao chép phần người tạo được xem

Hệ thống SHALL bỏ qua các trang trong cây mẫu mà người tạo không có quyền xem, và SHALL báo cho
người đó biết có phần bị bỏ qua.

#### Scenario: Mẫu chứa trang bị giới hạn
- **GIVEN** cây mẫu chứa một trang con người tạo không có quyền xem
- **WHEN** người đó tạo trang từ mẫu
- **THEN** trang bị giới hạn không được sao chép, và hệ thống báo rõ đã bỏ qua bao nhiêu trang

### Requirement: Bộ mẫu sẵn cho sinh viên

Hệ thống SHALL kèm sẵn bộ mẫu dành cho sinh viên gồm ít nhất ghi chép môn học, đồ án nhóm, kế
hoạch học kỳ và biên bản họp, dùng được ngay ở không gian mới mà không cần cài thêm.

#### Scenario: Không gian mới đã có mẫu để dùng
- **WHEN** người dùng tạo một không gian mới rồi mở danh sách mẫu
- **THEN** bốn mẫu sinh viên nêu trên có trong danh sách và tạo được trang từ chúng

#### Scenario: Sửa mẫu sẵn không ảnh hưởng không gian khác
- **WHEN** người dùng sửa mẫu biên bản họp trong không gian của mình
- **THEN** chỉ bản mẫu của không gian đó đổi, không gian khác giữ bản gốc
