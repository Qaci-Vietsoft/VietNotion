# version-history Specification

## Purpose

**Đợt:** MVP

Lưu lịch sử thay đổi của trang theo từng đợt sửa, xem khác biệt và khôi phục về bản cũ mà không
mất lịch sử. Tương ứng dòng "Lịch sử phiên bản, khôi phục trang".

## Requirements

### Requirement: Lưu phiên bản theo từng đợt sửa

Hệ thống SHALL gom các sửa đổi liên tiếp thành từng đợt và SHALL lưu một phiên bản cho mỗi đợt,
kèm thời điểm và những người đã sửa trong đợt đó.

#### Scenario: Một người sửa liên tục
- **WHEN** một người gõ liên tục trong mười phút rồi nghỉ
- **THEN** hệ thống lưu một phiên bản cho đợt đó thay vì một phiên bản cho mỗi lần gõ

#### Scenario: Nhiều người cùng sửa trong một đợt
- **WHEN** hai người cùng sửa trang trong một đợt
- **THEN** phiên bản của đợt đó ghi tên cả hai người

### Requirement: Xem khác biệt theo khối

Hệ thống SHALL hiện khác biệt giữa hai phiên bản ở mức khối, chỉ rõ khối nào được thêm, xóa, sửa
hoặc chuyển chỗ.

#### Scenario: So hai phiên bản
- **WHEN** người dùng so phiên bản hiện tại với phiên bản hôm qua
- **THEN** hệ thống liệt kê từng khối đã thêm, xóa, sửa hoặc chuyển chỗ

#### Scenario: Chỉ chuyển chỗ khối
- **WHEN** một khối chỉ bị chuyển chỗ mà nội dung không đổi
- **THEN** khác biệt ghi là chuyển chỗ, không ghi là xóa rồi thêm

### Requirement: Khôi phục tạo phiên bản mới

Hệ thống SHALL khôi phục trang về nội dung của một phiên bản cũ bằng cách tạo phiên bản mới, và
MUST không xóa phiên bản nào đã có.

#### Scenario: Khôi phục rồi đổi ý
- **WHEN** người dùng khôi phục về một phiên bản cũ rồi muốn quay lại nội dung trước khi khôi phục
- **THEN** phiên bản trước khi khôi phục vẫn còn trong lịch sử và khôi phục lại được

### Requirement: Lịch sử chịu phân quyền của trang

Hệ thống MUST chỉ cho người có quyền xem trang đọc lịch sử phiên bản của trang đó, và MUST chỉ
cho người có quyền sửa thực hiện khôi phục.

#### Scenario: Người chỉ có quyền xem
- **WHEN** người chỉ có quyền xem cố khôi phục một phiên bản
- **THEN** hệ thống từ chối và nội dung trang không đổi
