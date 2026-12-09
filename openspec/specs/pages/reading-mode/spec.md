# reading-mode Specification

## Purpose

**Đợt:** Beta

Chế độ đọc: bỏ bớt thành phần giao diện, chỉnh cỡ chữ và bề rộng cột chữ để đọc trang dài cho
đỡ mỏi. Tương ứng dòng "Chế độ đọc", đối chiếu với Immersive reader và Full page của OneNote.

## Requirements

### Requirement: Bật chế độ đọc

Hệ thống SHALL cho phép chuyển một trang sang chế độ đọc, trong đó thanh bên và thanh công cụ
soạn thảo được ẩn. Ở chế độ đọc, hệ thống MUST không nhận thay đổi nội dung.

#### Scenario: Gõ phím khi đang ở chế độ đọc
- **WHEN** người dùng gõ phím chữ trong khi trang đang ở chế độ đọc
- **THEN** nội dung trang không đổi

#### Scenario: Thoát chế độ đọc về đúng chỗ đang đọc
- **WHEN** người dùng cuộn xuống giữa trang rồi thoát chế độ đọc
- **THEN** trang trở lại chế độ soạn thảo ở đúng vị trí đang đọc

### Requirement: Chỉnh cách hiện khi đọc

Hệ thống SHALL cho phép đổi cỡ chữ, bề rộng cột chữ và giãn dòng ở chế độ đọc, và SHALL nhớ
lựa chọn đó cho lần đọc sau của cùng người dùng.

#### Scenario: Nhớ cỡ chữ đã chọn
- **WHEN** người dùng tăng cỡ chữ ở chế độ đọc rồi mở một trang khác ở chế độ đọc
- **THEN** trang mới hiện theo đúng cỡ chữ đã chọn

### Requirement: Chữ tiếng Việt không bị cắt dấu

Ở mọi cỡ chữ và giãn dòng cho chọn, hệ thống MUST hiện đủ dấu thanh và dấu mũ của chữ tiếng Việt.

#### Scenario: Dòng chữ có dấu chồng ở cỡ nhỏ nhất
- **WHEN** trang chứa chữ "Nghiên cứu Tiếng Việt" hiện ở cỡ chữ nhỏ nhất
- **THEN** mọi dấu thanh và dấu mũ hiện đủ, không bị cắt mất phần trên
