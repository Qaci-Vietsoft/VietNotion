# automations Specification

## Purpose

**Đợt:** Beta

Quy tắc tự động dạng "khi A thì làm B" chạy trên dữ liệu của không gian, có giới hạn và nhật ký
để không chạy loạn. Tương ứng dòng "Tự động hóa".

## Requirements

### Requirement: Quy tắc khi A thì làm B

Hệ thống SHALL cho định nghĩa quy tắc gồm một sự kiện kích hoạt, điều kiện tùy chọn và một hoặc
nhiều hành động, và SHALL chạy quy tắc khi sự kiện xảy ra và điều kiện đúng.

#### Scenario: Quy tắc chạy khi điều kiện đúng
- **GIVEN** quy tắc đặt người làm thành An khi trạng thái chuyển sang Đang làm
- **WHEN** một hàng chuyển sang trạng thái Đang làm
- **THEN** người làm của hàng đó được đặt thành An

#### Scenario: Điều kiện không đúng
- **WHEN** sự kiện xảy ra nhưng điều kiện không thỏa
- **THEN** không hành động nào chạy và nhật ký ghi rằng quy tắc bị bỏ qua

### Requirement: Mỗi sự kiện chạy đúng một lần

Hệ thống MUST đảm bảo mỗi sự kiện làm quy tắc chạy đúng một lần, kể cả khi tiến trình nền khởi
động lại giữa chừng.

#### Scenario: Tiến trình nền chết giữa chừng
- **GIVEN** một hành động đã chạy nhưng chưa kịp đánh dấu hoàn tất
- **WHEN** tiến trình nền khởi động lại và xử lý tiếp
- **THEN** hành động đó không chạy lần thứ hai

#### Scenario: Hai tiến trình nền cùng chạy
- **WHEN** hai tiến trình nền cùng lấy việc từ hàng đợi
- **THEN** mỗi sự kiện chỉ được một tiến trình xử lý

### Requirement: Thử lại khi hành động lỗi

Hệ thống SHALL thử lại hành động thất bại với khoảng cách giãn dần tới số lần tối đa đã định,
và SHALL đánh dấu thất bại hẳn kèm lý do khi hết lượt.

#### Scenario: Lỗi tạm thời rồi thành công
- **WHEN** hành động lỗi ở lần đầu rồi thành công ở lần thử lại
- **THEN** hành động được tính là thành công và nhật ký ghi đủ số lần đã thử

#### Scenario: Hết số lần thử
- **WHEN** hành động thất bại hết số lần tối đa
- **THEN** hệ thống dừng thử lại, ghi lý do vào nhật ký, và không chặn các quy tắc khác

### Requirement: Giới hạn quy tắc gọi lẫn nhau

Hệ thống MUST giới hạn độ sâu của chuỗi quy tắc kích hoạt lẫn nhau và MUST dừng chuỗi khi vượt
giới hạn.

#### Scenario: Hai quy tắc kích hoạt lẫn nhau
- **GIVEN** quy tắc A gây ra sự kiện kích hoạt quy tắc B, và B gây ra sự kiện kích hoạt A
- **WHEN** quy tắc A chạy lần đầu
- **THEN** chuỗi dừng khi chạm giới hạn độ sâu và nhật ký ghi rõ đã dừng vì vòng lặp

### Requirement: Nhật ký chạy quy tắc

Hệ thống SHALL ghi lại mỗi lần chạy quy tắc gồm thời điểm, sự kiện kích hoạt, kết quả từng hành
động và lý do thất bại nếu có, và SHALL cho người quản trị không gian xem nhật ký đó.

#### Scenario: Xem vì sao quy tắc không chạy
- **WHEN** người quản trị mở nhật ký của một quy tắc
- **THEN** nhật ký cho biết từng lần kích hoạt gần đây đã chạy, bị bỏ qua hay thất bại, kèm lý do

### Requirement: Hành động của quy tắc chịu phân quyền

Hệ thống MUST chạy hành động của quy tắc với quyền của người tạo quy tắc, và MUST không cho quy
tắc đọc hoặc ghi dữ liệu nằm ngoài quyền đó.

#### Scenario: Người tạo quy tắc mất quyền
- **GIVEN** người tạo quy tắc đã mất quyền sửa trang đích
- **WHEN** quy tắc được kích hoạt
- **THEN** hành động không chạy và nhật ký ghi là bị từ chối vì thiếu quyền
