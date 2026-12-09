# page-links Specification

## Purpose

**Đợt:** MVP

Liên kết từ trang này sang trang khác và danh sách liên kết ngược ở mỗi trang, với liên kết lưu
theo định danh trang nên không gãy khi đổi tên. Tương ứng dòng "Liên kết giữa các trang, liên
kết ngược".

## Requirements

### Requirement: Liên kết lưu theo định danh trang

Hệ thống SHALL lưu liên kết giữa các trang theo định danh trang, không theo tiêu đề, và SHALL
hiện tiêu đề hiện hành của trang đích mỗi lần đọc.

#### Scenario: Đổi tên trang đích
- **WHEN** trang đích được đổi tiêu đề
- **THEN** mọi liên kết trỏ tới nó hiện tiêu đề mới và vẫn mở đúng trang

#### Scenario: Trang đích vào thùng rác
- **WHEN** trang đích bị đưa vào thùng rác
- **THEN** liên kết hiện rõ là trang đã xóa và không mở được cho tới khi trang được khôi phục

### Requirement: Liên kết ngược chỉ hiện trang người xem có quyền

Hệ thống SHALL hiện ở mỗi trang danh sách các trang đang trỏ tới nó, và SHALL lọc danh sách đó
theo quyền xem của người đang xem.

#### Scenario: Liên kết ngược từ trang bị giới hạn
- **GIVEN** trang A trỏ tới trang B, và người xem không có quyền xem trang A
- **WHEN** người đó mở trang B
- **THEN** trang A không xuất hiện trong danh sách liên kết ngược, kể cả tiêu đề

#### Scenario: Mất quyền sau khi đã mở trang
- **GIVEN** người dùng đang mở trang B và thấy liên kết ngược từ trang A
- **WHEN** quyền xem trang A của người đó bị thu hồi
- **THEN** lần đọc liên kết ngược tiếp theo không còn trang A

### Requirement: Cập nhật liên kết khi sao chép cây trang

Hệ thống SHALL sửa các liên kết nội bộ khi sao chép một cây trang, sao cho liên kết giữa hai
trang cùng nằm trong cây được sao chép trỏ tới bản sao, không trỏ về bản gốc.

#### Scenario: Sao chép cây có liên kết nội bộ
- **GIVEN** cây gồm trang A và trang B, trong đó A trỏ tới B
- **WHEN** người dùng sao chép cả cây
- **THEN** bản sao của A trỏ tới bản sao của B, còn A gốc vẫn trỏ tới B gốc

#### Scenario: Liên kết ra ngoài cây được sao chép
- **GIVEN** trang A trong cây trỏ tới trang C nằm ngoài cây
- **WHEN** người dùng sao chép cây
- **THEN** bản sao của A vẫn trỏ tới chính trang C
