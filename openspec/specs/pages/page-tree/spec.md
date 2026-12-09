# page-tree Specification

## Purpose

**Đợt:** MVP

Quản lý cây trang của một không gian: trang lồng nhau không giới hạn cấp, di chuyển trang,
đưa vào thùng rác và khôi phục. Tương ứng dòng "Trang lồng nhau không giới hạn cấp".

## Requirements

### Requirement: Trang lồng nhau không giới hạn cấp

Hệ thống SHALL cho phép mỗi trang có một trang cha tùy ý trong cùng không gian, không giới hạn
số cấp lồng nhau, và SHALL trả về cây con của một trang trong một lần gọi.

#### Scenario: Tạo trang con ở cấp sâu
- **WHEN** người dùng có quyền sửa tạo trang con dưới một trang đã ở cấp thứ 20
- **THEN** trang mới được tạo ở cấp thứ 21 và hiện đúng vị trí trong cây

#### Scenario: Lấy cả cây con
- **WHEN** hệ thống được hỏi cây con của một trang có 500 trang hậu duệ
- **THEN** hệ thống trả về toàn bộ hậu duệ kèm quan hệ cha con trong một lần gọi

### Requirement: Chặn chu trình khi chuyển trang

Hệ thống SHALL từ chối mọi thao tác chuyển trang khiến một trang trở thành hậu duệ của chính nó,
và SHALL giữ nguyên cây như trước khi thao tác.

#### Scenario: Chuyển trang vào chính trang con của nó
- **WHEN** người dùng chuyển trang A vào dưới trang B, trong đó B là hậu duệ của A
- **THEN** hệ thống từ chối, nêu lý do, và cây không đổi

#### Scenario: Hai người cùng chuyển trang tạo thành vòng
- **GIVEN** hai yêu cầu chuyển trang đồng thời mà nếu áp dụng cả hai sẽ tạo thành vòng
- **WHEN** hệ thống xử lý yêu cầu thứ hai
- **THEN** yêu cầu thứ hai bị từ chối và cây vẫn không có vòng

### Requirement: Thùng rác theo cả cây

Hệ thống SHALL đưa cả cây con vào thùng rác khi xóa một trang, SHALL giữ nguyên quan hệ cha con
bên trong cây đã xóa, và SHALL không hiện trang trong thùng rác ở cây trang bình thường.

#### Scenario: Xóa trang có trang con
- **WHEN** người dùng xóa một trang có 3 trang con
- **THEN** cả 4 trang vào thùng rác và biến mất khỏi cây trang

#### Scenario: Thiếu quyền ở một trang con
- **GIVEN** trong cây con có một trang người dùng không có quyền sửa
- **WHEN** người dùng xóa trang gốc của cây đó
- **THEN** hệ thống từ chối cả thao tác và không trang nào bị xóa

### Requirement: Khôi phục trang từ thùng rác

Hệ thống SHALL khôi phục cả cây đã xóa về đúng vị trí cũ, và SHALL đưa trang khôi phục ra cấp
ngoài cùng khi trang cha cũ không còn tồn tại.

#### Scenario: Khôi phục khi trang cha vẫn còn
- **WHEN** người dùng khôi phục một cây đã xóa mà trang cha cũ vẫn tồn tại
- **THEN** cả cây hiện lại đúng dưới trang cha cũ với quan hệ cha con như trước

#### Scenario: Khôi phục khi trang cha đã mất
- **GIVEN** trang cha cũ đã bị xóa vĩnh viễn
- **WHEN** người dùng khôi phục cây đã xóa
- **THEN** trang gốc của cây hiện ở cấp ngoài cùng và các trang con vẫn gắn đúng vào nó
