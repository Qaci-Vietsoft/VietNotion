# filter-sort-group Specification

## Purpose

**Đợt:** MVP

Lọc, sắp xếp và nhóm dữ liệu trong một chế độ xem, với thứ tự chữ cái đúng quy tắc tiếng Việt.
Tương ứng dòng "Lọc, sắp xếp, nhóm".

## Requirements

### Requirement: Điều kiện lọc ghép bằng AND và OR

Hệ thống SHALL cho phép ghép nhiều điều kiện lọc bằng AND và OR có lồng nhóm, và SHALL lưu bộ
điều kiện kèm chế độ xem.

#### Scenario: Điều kiện lồng nhau
- **WHEN** người dùng đặt lọc "trạng thái là Đang làm VÀ (người làm là An HOẶC mức ưu tiên là Gấp)"
- **THEN** chỉ các hàng thỏa cả biểu thức đó hiện ra

#### Scenario: Bộ lọc còn sau khi mở lại
- **WHEN** người dùng đóng rồi mở lại chế độ xem
- **THEN** bộ điều kiện lọc vẫn như lúc đặt

### Requirement: Lọc chạy ở server và theo quyền

Hệ thống MUST thực hiện lọc ở server trên tập dữ liệu người dùng có quyền xem, và MUST không
trả về hàng nằm ngoài quyền đó kể cả khi hàng thỏa điều kiện lọc.

#### Scenario: Hàng ngoài quyền thỏa điều kiện
- **GIVEN** một hàng thỏa điều kiện lọc nhưng người dùng không có quyền xem
- **WHEN** người dùng chạy bộ lọc
- **THEN** hàng đó không xuất hiện và cũng không được tính vào tổng số kết quả

### Requirement: Sắp xếp đúng thứ tự chữ cái tiếng Việt

Hệ thống SHALL sắp xếp chữ theo quy tắc chữ cái tiếng Việt, và SHALL coi hai cách viết Unicode
khác nhau của cùng một chữ là bằng nhau.

#### Scenario: Thứ tự chữ có dấu
- **WHEN** người dùng sắp xếp tăng dần một cột chứa "Đức", "An", "Ân", "Bình"
- **THEN** thứ tự kết quả là An, Ân, Bình, Đức

#### Scenario: Hai cách viết Unicode của một chữ
- **GIVEN** cùng một tên được nhập ở hai dạng tổ hợp Unicode khác nhau
- **WHEN** người dùng sắp xếp cột đó
- **THEN** hai giá trị nằm cạnh nhau như hai chữ bằng nhau, không tách thành hai cụm

### Requirement: Ô trống luôn xếp cuối

Hệ thống SHALL xếp các ô trống xuống cuối danh sách ở cả thứ tự tăng dần và giảm dần.

#### Scenario: Đảo chiều sắp xếp
- **WHEN** người dùng đổi từ tăng dần sang giảm dần trên cột có ô trống
- **THEN** các ô trống vẫn nằm cuối danh sách

### Requirement: Nhóm theo giá trị cột

Hệ thống SHALL cho nhóm các hàng theo giá trị một cột, SHALL hiện số hàng trong mỗi nhóm, và
SHALL gom các hàng không có giá trị vào một nhóm riêng.

#### Scenario: Nhóm theo người làm
- **WHEN** người dùng nhóm theo cột người làm
- **THEN** mỗi người thành một nhóm có số hàng kèm theo, và hàng chưa giao nằm trong nhóm riêng

### Requirement: Phân trang theo con trỏ

Hệ thống SHALL trả kết quả theo trang bằng con trỏ, và MUST không lặp hay bỏ sót hàng khi dữ
liệu thay đổi giữa hai lần lấy trang.

#### Scenario: Có hàng mới chèn vào giữa lúc duyệt
- **GIVEN** người dùng đã lấy trang đầu của một danh sách dài
- **WHEN** một hàng mới được thêm vào trước khi người dùng lấy trang kế
- **THEN** trang kế không lặp lại hàng nào của trang đầu
