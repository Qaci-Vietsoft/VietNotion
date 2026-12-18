# Ticket VietNotion

Mỗi việc còn lại là một tệp `Txx-*.md` trong thư mục này. Bảng dưới là nơi xem nhanh đã làm tới đâu.

**Cách dùng**
- Bắt đầu một ticket: sửa **Trạng thái** thành `Đang làm`, điền **Người nhận / PR** (tên người hoặc `agent`, nhánh, PR) ở cả tệp ticket và bảng dưới.
- Xong: tick các mục **Xong khi**, đổi trạng thái thành `Xong`, ghi PR đã merge. Chưa tick đủ thì chưa `Xong`.
- **Ai làm**: `Agent` = việc giao cho agent AI (code, test); `Người` = cần thành viên nhóm (thiết kế, thử trên thiết bị thật, quyết định nghiệp vụ); `Cả hai` = chia phần trong ticket.
- Chỉ ghi `Xong` khi đã thử trên giao diện thật, không chỉ test xanh.

Lập ngày 17/12/2026, sau bản 1.3. Phase 1 (phần agent) xong ở bản 1.4 (bảng vẽ có viết tay, trang giới thiệu, trang đăng nhập riêng).

## Phase 1: nền móng và việc nhỏ thấy ngay (bản 1.4)

| Ticket | Việc | Ai làm | Ước lượng | Phụ thuộc | Trạng thái | Người nhận / PR |
|---|---|---|---|---|---|---|
| [T01](T01-sua-test-sua-chung-thoi-gian-thuc-bi-chap-chon.md) | Sửa test sửa chung thời gian thực bị chập chờn | Agent | 0,5 ngày | — | Xong (1.4) | agent, PR #18 |
| [T02](T02-nang-thu-vien-rust-co-lo-hong-zip-lopdf-printpdf.md) | Nâng thư viện Rust có lỗ hổng (zip, lopdf/printpdf, quick-xml, jsonwebtoken) | Agent | 1 ngày | — | Xong (1.4) | agent, PR #21 |
| [T03](T03-nang-thu-vien-web-co-lo-hong-vite-vitest-nanoid.md) | Nâng thư viện web có lỗ hổng (vite, vitest, nanoid, lodash-es) | Agent | 0,5 ngày | — | Xong (1.4) | agent; sửa xung đột katex với T04 ở bản 1.4, PR #22 |
| [T04](T04-hien-thi-cong-thuc-toan-bang-katex.md) | Hiển thị công thức toán bằng KaTeX | Agent | 0,5 ngày | — | Xong (1.4) | agent, PR #19 |
| [T05](T05-cot-nguoi-phu-trach-trong-bang-du-lieu-va-viec-c.md) | Cột Người phụ trách trong bảng dữ liệu và 'Việc của tôi' | Agent | 1–1,5 ngày | — | Xong (1.4) | agent, PR #23 |
| [T06](T06-thu-but-cam-ung-tren-ipad-may-co-but.md) | Thử bút cảm ứng trên iPad / máy có bút | Người | 0,5 ngày | — | Chưa làm | |
| [T07](T07-mot-lenh-phat-hanh-dung-va-dua-web-may-chu-len-m.md) | Một lệnh phát hành: dựng và đưa web, máy chủ lên mạng | Agent | 0,5 ngày | — | Xong (1.4) | agent; chưa chạy thật lần nào, PR #20 |

## Phase 2: làm việc nhóm

| Ticket | Việc | Ai làm | Ước lượng | Phụ thuộc | Trạng thái | Người nhận / PR |
|---|---|---|---|---|---|---|
| [T08](T08-sua-chung-thoi-gian-thuc-thay-con-tro-cua-nhau.md) | Sửa chung thời gian thực, thấy con trỏ của nhau | Agent | 2–3 ngày | T01 | Xong (lên mạng 18/12) | agent, PR #31; giao diện con trỏ tạm, chờ T09 |
| [T09](T09-quyet-dinh-giao-dien-con-tro-va-ten-nguoi-dang-s.md) | Quyết định giao diện con trỏ và tên người đang sửa | Người | 0,5 ngày | — | Chưa làm | |
| [T10](T10-xuat-ban-web-co-mat-khau-va-han-dung.md) | Xuất bản web có mật khẩu và hạn dùng | Agent | 1 ngày | — | Xong (lên mạng 18/12) | agent, PR #30 |
| [T11](T11-cai-vietnotion-nhu-app-tu-trinh-duyet-pwa.md) | Cài VietNotion như app từ trình duyệt (PWA) | Agent | 0,5 ngày | — | Xong (lên mạng 18/12) | agent, PR #29; chưa thử Safari iOS thật |

## Phase 3: tìm kiếm và AI (dòng anhpt140 phụ trách)

| Ticket | Việc | Ai làm | Ước lượng | Phụ thuộc | Trạng thái | Người nhận / PR |
|---|---|---|---|---|---|---|
| [T12](T12-chon-mo-hinh-nhung-tieng-viet-va-noi-chay.md) | Chọn mô hình nhúng tiếng Việt và nơi chạy | Người | 0,5 ngày | — | Chưa làm | |
| [T13](T13-tim-kiem-ngu-nghia-nhung-vector-tron-rrf.md) | Tìm kiếm ngữ nghĩa: nhúng + vector + trộn RRF | Agent | 2–3 ngày | T12 | Chưa làm | |
| [T14](T14-bo-cau-hoi-chuan-de-do-chat-luong-tim-kiem-va-ho.md) | Bộ câu hỏi chuẩn để đo chất lượng tìm kiếm và hỏi đáp | Cả hai | 1 ngày | — | Đang làm | agent: script đo xong, 74 câu nháp chờ nhóm duyệt |
| [T15](T15-ai-tu-dien-cot-trong-bang-du-lieu.md) | AI tự điền cột trong bảng dữ liệu | Agent | 1,5 ngày | T13 | Chưa làm | |

## Phase 4: cần quyết định trước khi làm

| Ticket | Việc | Ai làm | Ước lượng | Phụ thuộc | Trạng thái | Người nhận / PR |
|---|---|---|---|---|---|---|
| [T16](T16-quyet-dinh-ghi-am-va-chuyen-giong-noi-thanh-chu.md) | Quyết định ghi âm và chuyển giọng nói thành chữ | Người | 0,5 ngày | — | Chưa làm | |
| [T17](T17-thiet-ke-ghi-nhanh-sticky-notes.md) | Thiết kế ghi nhanh (sticky notes) | Người | 0,5 ngày | — | Chưa làm | |
| [T18](T18-dang-nhap-doanh-nghiep-sso-f-eco.md) | Đăng nhập doanh nghiệp (SSO F-Eco) | Người | — | — | Chưa làm | |
| [T19](T19-mentor-quyet-quan-ly-du-an-lam-trong-vietnotion.md) | Mentor quyết: quản lý dự án làm trong VietNotion hay app khác | Người | — | — | Chưa làm | |

