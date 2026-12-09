# workspaces-permissions Specification

## Purpose

**Đợt:** MVP

Không gian làm việc của nhóm, vai trò thành viên, và phân quyền tới từng trang, với một hàm
kiểm quyền duy nhất mà mọi đường vào dữ liệu đều phải đi qua. Tương ứng dòng "Không gian nhóm,
phân quyền theo trang".

## Requirements

### Requirement: Bốn vai trò trên một trang

Hệ thống SHALL hỗ trợ bốn vai trò trên một trang theo thứ tự quyền giảm dần: chủ, sửa, nhận xét
và xem.

#### Scenario: Vai trò nhận xét không sửa được nội dung
- **WHEN** người có vai trò nhận xét cố sửa nội dung một khối
- **THEN** hệ thống từ chối và nội dung không đổi

#### Scenario: Vai trò xem không để lại được nhận xét
- **WHEN** người có vai trò xem cố tạo một nhận xét
- **THEN** hệ thống từ chối

### Requirement: Trang con thừa hưởng quyền của trang cha

Hệ thống SHALL cho một trang thừa hưởng quyền từ trang cha hoặc đặt quyền riêng, và khi đặt
riêng SHALL dừng việc thừa hưởng từ cấp trên.

#### Scenario: Cấp quyền ở trang cha
- **WHEN** người chủ cấp quyền sửa cho một người ở trang cha
- **THEN** người đó có quyền sửa ở mọi trang con đang thừa hưởng

#### Scenario: Trang con đặt quyền riêng
- **GIVEN** một trang con đã đặt quyền riêng
- **WHEN** quyền ở trang cha thay đổi
- **THEN** quyền ở trang con đó không đổi

### Requirement: Một hàm kiểm quyền dùng chung

Hệ thống MUST quyết định mọi truy cập dữ liệu qua cùng một hàm kiểm quyền, dùng chung cho giao
diện, API, tìm kiếm, hỏi đáp, xuất file và thông báo.

#### Scenario: Trang bị giới hạn không lọt qua đường nào
- **GIVEN** một người không có quyền xem trang X
- **WHEN** người đó lần lượt tìm kiếm, hỏi đáp, gọi API, xuất file và mở liên kết ngược
- **THEN** không đường nào trả về nội dung, tiêu đề hay sự tồn tại của trang X

#### Scenario: Thu hồi quyền có hiệu lực ngay
- **GIVEN** một người đang mở trang X
- **WHEN** quyền xem của người đó bị thu hồi
- **THEN** yêu cầu tiếp theo của người đó tới trang X bị từ chối

### Requirement: Thành viên không gian

Hệ thống SHALL quản lý danh sách thành viên của mỗi không gian, và MUST không cho người ngoài
không gian truy cập bất kỳ trang nào của không gian đó.

#### Scenario: Người ngoài không gian
- **WHEN** một người không phải thành viên gọi tới một trang trong không gian
- **THEN** hệ thống từ chối, kể cả khi trang đó có cấp quyền riêng cho người đó

### Requirement: Người quản trị không tự đọc được trang riêng tư

Hệ thống MUST không cho người quản trị không gian đọc nội dung trang riêng tư của người khác chỉ
nhờ vai trò quản trị, và SHALL ghi nhật ký khi quản trị nhận quyền trên trang của người đã rời đi.

#### Scenario: Quản trị mở trang riêng tư của người khác
- **WHEN** người quản trị mở một trang riêng tư mà mình không được cấp quyền
- **THEN** hệ thống từ chối

#### Scenario: Thành viên rời không gian
- **WHEN** người quản trị nhận quyền chủ trên trang của một thành viên vừa bị gỡ
- **THEN** việc chuyển quyền được ghi vào nhật ký kèm người thực hiện và thời điểm
