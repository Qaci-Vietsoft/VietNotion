# Proposal

## Why

Sau đợt Beta, phần còn thiếu so với OneNote là những thứ không phải chữ: tiếng nói, chữ viết
tay và chữ nằm trong ảnh. Hai đường nối còn lại trong F-Eco cũng xếp vào đợt này. Hai bảng đã chốt ở gốc repo quyết định phạm vi: `vietnotion_technical.csv` nêu kiến trúc mục
tiêu của từng tính năng, `vietnotion_mapping.csv` đối chiếu VietNotion với OneNote, Loop, Docs,
Keep và Sites rồi xếp mỗi dòng vào một đợt. Ba thay đổi `build-mvp`, `build-beta` và `build-ga`
ứng với ba đợt đó.

## What Changes

Chồng lên bản nền do `build-beta` để lại.

Ba tính năng nội dung mới đều sinh ra chữ từ nguồn không phải chữ: gỡ băng bản ghi âm, nét viết
tay, và chữ đọc từ ảnh. Chữ sinh ra đi vào cùng chỉ mục tìm kiếm và cùng lớp che định danh với
nội dung gõ tay, nên không thêm đường rò mới.

Hai đường nối F-Eco còn lại là nhúng khối VietNotion vào thư VietMail và lưu trang web từ
VietBrowser. Nội dung lấy từ web không được tin cậy nên phải lọc mã kịch bản trước khi lưu.

Ngoài phạm vi đợt này: nhận xét dạng luồng thảo luận, thư viện mẫu dùng chung toàn tổ chức, và
quản trị cấp tổ chức.

## Capabilities

### New Capabilities

| Tính năng | Vị trí spec | Mô tả |
|---|---|---|
| **Trang và khối** | | |
| | `audio-notes` | Ghi âm trong trang và gỡ băng thành chữ, neo theo mốc thời gian. |
| | `handwriting` | Khung viết tay lưu theo nét, bút và bút dạ quang. |
| **Tìm kiếm và dữ liệu** | | |
| | `image-text` | Đọc chữ tiếng Việt trong ảnh và đưa vào chỉ mục tìm kiếm. |
| **Tích hợp F-Eco** | | |
| | `feco-app-interop` | Nhúng khối VietNotion vào thư VietMail. |
| | `web-clipper` | Lưu trang web từ VietBrowser thành trang, tải ảnh về, lọc mã kịch bản. |
