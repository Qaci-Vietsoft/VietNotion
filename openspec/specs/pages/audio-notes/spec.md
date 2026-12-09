# audio-notes Specification

## Purpose

**Đợt:** GA

Ghi âm ngay trong trang và gỡ băng thành chữ tiếng Việt, chữ gỡ ra neo theo mốc thời gian của
bản ghi. Tương ứng dòng "Audio recording, Transcribe", đối chiếu với OneNote.

## Requirements

### Requirement: Ghi âm trong trang

Hệ thống SHALL cho phép ghi âm vào một khối âm thanh của trang và SHALL hiện thời lượng trong
lúc ghi. Hệ thống SHALL xin phép dùng micro trước khi ghi.

#### Scenario: Người dùng từ chối quyền micro
- **WHEN** người dùng từ chối cho dùng micro
- **THEN** khối báo chưa có quyền và không có bản ghi nào được tạo

#### Scenario: Mất mạng giữa chừng không mất bản ghi
- **WHEN** mạng rớt trong lúc đang ghi âm
- **THEN** phần đã ghi được giữ trên máy và tải lên khi có mạng trở lại

### Requirement: Gỡ băng thành chữ tiếng Việt

Hệ thống SHALL gỡ băng bản ghi thành chữ tiếng Việt có dấu, chạy ở tiến trình nền, và SHALL
neo từng đoạn chữ vào mốc thời gian tương ứng trong bản ghi.

#### Scenario: Bấm vào chữ thì nhảy tới đúng chỗ
- **WHEN** người dùng bấm vào một câu trong phần chữ đã gỡ
- **THEN** bản ghi phát lại từ đúng mốc thời gian của câu đó

#### Scenario: Gỡ băng hỏng không làm mất tiếng
- **WHEN** việc gỡ băng thất bại
- **THEN** khối báo gỡ băng không thành và bản ghi vẫn phát lại được

### Requirement: Chữ gỡ băng đi qua lớp che định danh

Chữ gỡ băng SHALL được tìm kiếm và hỏi đáp như nội dung trang, và mọi phần chữ gửi cho mô hình
ngôn ngữ MUST đi qua lớp che định danh cá nhân.

#### Scenario: Bản ghi có số điện thoại
- **WHEN** chữ gỡ băng chứa một số điện thoại và người dùng hỏi đáp trên trang đó
- **THEN** số điện thoại được thay bằng ký hiệu thay thế trước khi gửi cho mô hình
