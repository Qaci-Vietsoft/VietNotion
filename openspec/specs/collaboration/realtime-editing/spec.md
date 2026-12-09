# realtime-editing Specification

## Purpose

**Đợt:** MVP

Nhiều người cùng sửa một trang và thấy thay đổi của nhau gần như tức thời, không ai mất chữ.
Tương ứng dòng "Nhiều người cùng sửa theo thời gian thực".

## Requirements

### Requirement: Sửa đồng thời không mất chữ

Hệ thống MUST hội tụ về cùng một nội dung ở mọi máy khi nhiều người sửa cùng một trang, và MUST
không làm mất chữ của người nào khi các sửa đổi không đè lên nhau.

#### Scenario: Hai người gõ ở hai đoạn khác nhau
- **WHEN** hai người cùng gõ vào hai khối khác nhau của một trang
- **THEN** cả hai máy đều hiện đủ nội dung của cả hai người

#### Scenario: Hai người gõ trong cùng một đoạn
- **WHEN** hai người cùng chèn chữ vào cùng một đoạn văn
- **THEN** mọi máy hội tụ về cùng một kết quả chứa chữ của cả hai, không ai bị xóa trắng

#### Scenario: Mất mạng rồi nối lại
- **GIVEN** một người mất mạng và tiếp tục gõ
- **WHEN** máy của người đó nối lại được
- **THEN** phần đã gõ được gộp vào trang và mọi máy hội tụ về cùng nội dung

### Requirement: Thay đổi lan tới người khác trong vài giây

Hệ thống SHALL đẩy thay đổi tới những người đang mở cùng trang trong vòng 2 giây ở điều kiện
mạng bình thường.

#### Scenario: Người kia đang mở cùng trang
- **WHEN** một người gõ thêm một câu
- **THEN** người kia thấy câu đó trong vòng 2 giây mà không cần tải lại trang

### Requirement: Thấy con trỏ và vùng chọn của nhau

Hệ thống SHALL hiện vị trí con trỏ và vùng chọn của những người khác đang mở cùng trang, kèm
tên người đó.

#### Scenario: Người khác di chuyển con trỏ
- **WHEN** một người di chuyển con trỏ sang khối khác
- **THEN** những người đang mở cùng trang thấy con trỏ đó đổi chỗ kèm tên

#### Scenario: Người khác rời trang
- **WHEN** một người đóng trang
- **THEN** con trỏ của người đó biến mất khỏi màn hình những người còn lại

### Requirement: Ngắt ngay khi mất quyền

Hệ thống MUST ngắt kết nối thời gian thực của một người ngay khi quyền sửa hoặc quyền xem của
người đó bị thu hồi, và MUST không nhận thêm thay đổi từ người đó.

#### Scenario: Thu hồi quyền khi đang sửa
- **GIVEN** một người đang mở và sửa trang
- **WHEN** quyền của người đó bị thu hồi
- **THEN** kết nối bị ngắt, thay đổi gửi lên sau đó bị từ chối, và người đó được báo lý do

### Requirement: Không vẽ lại khi người dùng đang gõ tiếng Việt

Hệ thống MUST không vẽ lại vùng đang soạn khi bộ gõ đang ghép chữ, kể cả khi có thay đổi từ
người khác tới.

#### Scenario: Thay đổi của người khác tới giữa lúc ghép chữ
- **GIVEN** người dùng đang gõ dở một chữ bằng Telex
- **WHEN** thay đổi của người khác tới cùng trang
- **THEN** chữ đang gõ không bị vỡ, và thay đổi kia được áp sau khi người dùng gõ xong chữ
