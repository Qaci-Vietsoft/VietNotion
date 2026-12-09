# public-sharing Specification

## Purpose

**Đợt:** Beta

Chia sẻ một trang ra web bằng liên kết chỉ đọc, có mật khẩu, hạn dùng và thu hồi được.
Tương ứng dòng "Chia sẻ công khai ra web".

## Requirements

### Requirement: Liên kết công khai chỉ đọc

Hệ thống SHALL tạo liên kết công khai chứa dấu hiệu ngẫu nhiên khó đoán, và MUST chỉ cho đọc
qua liên kết đó, không cho sửa dưới bất kỳ hình thức nào.

#### Scenario: Người lạ mở liên kết
- **WHEN** một người chưa đăng nhập mở liên kết công khai
- **THEN** người đó đọc được nội dung trang nhưng mọi thao tác sửa đều bị từ chối

#### Scenario: Đoán liên kết
- **WHEN** một yêu cầu dùng dấu hiệu sai
- **THEN** hệ thống từ chối và không tiết lộ trang có tồn tại hay không

### Requirement: Phạm vi chia sẻ dừng ở cây được chọn

Hệ thống MUST chỉ công khai trang được chia sẻ và các trang con nếu người chia sẻ chọn như vậy,
và MUST không để lộ trang khác qua liên kết nội bộ hay liên kết ngược.

#### Scenario: Trang công khai trỏ tới trang riêng tư
- **GIVEN** trang được chia sẻ có liên kết tới một trang không được chia sẻ
- **WHEN** người lạ bấm vào liên kết đó
- **THEN** hệ thống từ chối và không hiện tiêu đề của trang riêng tư

### Requirement: Mật khẩu và hạn dùng

Hệ thống SHALL cho đặt mật khẩu và hạn dùng cho liên kết công khai, và MUST từ chối truy cập khi
sai mật khẩu hoặc đã quá hạn.

#### Scenario: Liên kết hết hạn
- **WHEN** một người mở liên kết đã quá hạn dùng
- **THEN** hệ thống từ chối và nêu rằng liên kết đã hết hạn

#### Scenario: Sai mật khẩu nhiều lần
- **WHEN** một người nhập sai mật khẩu nhiều lần liên tiếp
- **THEN** hệ thống hạn chế số lần thử tiếp theo

### Requirement: Thu hồi có hiệu lực ngay

Hệ thống MUST chặn mọi truy cập qua một liên kết công khai ngay khi liên kết đó bị thu hồi.

#### Scenario: Thu hồi khi có người đang xem
- **GIVEN** một người lạ đang mở trang qua liên kết công khai
- **WHEN** người chủ thu hồi liên kết
- **THEN** yêu cầu tiếp theo của người đó bị từ chối

### Requirement: Mặc định không cho máy tìm kiếm lập chỉ mục

Hệ thống SHALL mặc định yêu cầu máy tìm kiếm không lập chỉ mục trang công khai, và SHALL chỉ bỏ
yêu cầu đó khi người chủ chọn như vậy.

#### Scenario: Chia sẻ mà không đổi thiết lập
- **WHEN** người chủ tạo liên kết công khai và không đổi gì thêm
- **THEN** trang được phục vụ kèm yêu cầu không lập chỉ mục

### Requirement: Cảnh báo khi trang chứa định danh cá nhân

Hệ thống SHALL quét trang trước khi tạo liên kết công khai và SHALL cảnh báo khi phát hiện định
danh cá nhân, nêu rõ tìm thấy ở đâu, trước khi người chủ xác nhận.

#### Scenario: Trang có số căn cước
- **WHEN** người chủ chia sẻ một trang có chứa số căn cước công dân
- **THEN** hệ thống cảnh báo và chỉ tạo liên kết sau khi người chủ xác nhận
