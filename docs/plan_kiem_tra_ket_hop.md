# Kế hoạch kiểm tra logic kết hợp (15/12/2026)

Từng chức năng đã chạy đúng khi đứng riêng. Lỗi nằm ở chỗ chúng gặp nhau: một thao tác đổi trạng thái (mời ra khỏi không gian, đổi quyền, bỏ thùng rác…) mà các chức năng khác không theo kịp. Ví dụ đã thấy: bỏ trang vào thùng rác nhưng tìm kiếm và Copilot vẫn đọc được trang đó.

## Cách làm

Lấy **sự kiện đổi trạng thái** làm hàng, **chỗ đọc dữ liệu** làm cột. Mỗi ô là một câu hỏi: "sau sự kiện này, chỗ đó có hiện đúng không?". Mỗi nhóm ô thành một bài kiểm kịch bản chạy trên PostgreSQL thật (`crates/server/tests/ket_hop_*.rs`), gọi đúng API như giao diện gọi. Bài kiểm đỏ thì sửa máy chủ, bài kiểm ở lại để giữ.

### Sự kiện (hàng)

| | Sự kiện |
|---|---|
| A | Vào / rời không gian: chấp nhận lời mời, bị mời ra, khách thành thành viên |
| B | Đổi quyền trang: quyền chung, cấp/gỡ riêng, tách khỏi trang cha, trang riêng tư |
| C | Chuyển trang trong cây |
| D | Bỏ thùng rác, khôi phục, xoá hẳn |
| E | Tạo từ mẫu, sao chép, nhập (Notion, Markdown), khôi phục sao lưu |
| F | Sửa cùng lúc: tự lưu, cùng sửa thời gian thực, ngoại tuyến, khôi phục phiên bản, AI chèn |

### Chỗ đọc dữ liệu (cột)

1. Cây trang, trang chủ, liên kết `#/p/<id>`
2. Tìm kiếm
3. Copilot / Hỏi VietNotion
4. Liên kết giữa trang, "trang trỏ tới đây", gõ @ chọn trang
5. Nhận xét, @người, thông báo
6. Bảng dữ liệu: hàng, quan hệ, tổng hợp, tự động hoá
7. Duyệt tài liệu
8. Xuất bản ra web
9. Xuất tệp, sao lưu
10. API token, MCP, webhook
11. Danh sách thành viên, nhật ký kiểm toán

## Thứ tự làm

**Đợt 1 — lộ dữ liệu (làm trước).** D×(1–9) và A/B×(2–6, 11). Đây là chỗ một người thấy thứ không được thấy.
- Lỗi đã thấy khi rà: trang trong thùng rác vẫn vào tìm kiếm và Copilot (bảng `page_trash` không ai ghi); "trang trỏ tới đây" vẫn liệt kê trang trong thùng rác; khách xem được cả danh sách email thành viên không gian.

**Đợt 2 — đúng chỗ, đúng người.** C×(1, 4, 6, 7), E×(1, 2, 6, 8): trang chuyển chỗ, tạo từ mẫu, sao chép, nhập thì quyền, liên kết, bảng, xuất bản đi theo đúng.

**Đợt 3 — sửa cùng lúc.** F: các đường ghi nội dung không đè mất chữ của nhau.

**Đợt 4 — giao diện theo kịp.** Sau mỗi sự kiện, màn hình tự cập nhật (cây trang, nút theo quyền, thông báo), kiểm bằng trình duyệt với hai tài khoản.

## Kết quả

Bảng dưới được điền dần: ✅ đúng (có bài kiểm), 🔧 đã sửa (có bài kiểm), ⬜ chưa kiểm.

| Ô | Kết quả | Ghi chú |
|---|---|---|
| D × 1 cây trang | ✅ | `ket_hop_thung_rac.rs` |
| D × 1 liên kết `#/p/` mở thẳng trang trong thùng rác | 🔧 | trả 200 → nay 404 (mọi thao tác ở `data.rs` từ chối trang trong thùng rác) |
| D × 2 tìm kiếm | 🔧 | chỉ mục lọc theo bảng `page_trash` không ai ghi → nay lọc `deleted_at`, lọc cả lúc trả kết quả (chỉ mục giữ 60 giây); bài kiểm cũ giả lập sai đã sửa |
| D × 3 Copilot | 🔧 | cùng nguyên nhân với tìm kiếm |
| D × 4 "trang trỏ tới đây" | 🔧 | còn liệt kê trang trong thùng rác |
| D × 4 "trang này trỏ tới" | ✅ | cố ý giữ, đánh dấu không mở được |
| D × 5 thông báo | 🔧 | còn trỏ vào trang trong thùng rác; nay ẩn, khôi phục thì hiện lại |
| D × 6 hàng của bảng dữ liệu | ✅ | bảng vào thùng rác thì hàng biến khỏi tìm kiếm, Copilot |
| D × 8 xuất bản ra web | ✅ | |
| (mới) trang mẫu trong tìm kiếm, Copilot | 🔧 | mẫu là khuôn, không phải tài liệu: nay không vào chỉ mục |
| A × 1–5, 11 bị mời ra khỏi không gian | ✅ | `ket_hop_thanh_vien.rs` |
| B × 1–5 trang thành riêng tư | ✅ | |
| A × 11 khách xem danh sách thành viên | 🔧 | khách thấy email cả công ty → nay chỉ thấy chính mình |
| A × 2, 3 khách tìm kiếm, Copilot | ✅ | chỉ ra đúng trang được mời |
| E × quyền: sao chép trang riêng tư | 🔧 | bản sao ra cấp ngoài cùng tự mở cho cả không gian → nay mang đúng quyền chung của bản gốc (`ket_hop_sao_chep.rs`) |
| E × 8 bản sao và liên kết công khai | ✅ | bản sao không tự công khai |
| E × quyền: khôi phục sao lưu | 🔧 | cây dựng lại (có thể chứa trang riêng của người khác) mở cho cả không gian → nay chỉ người khôi phục thấy |
| C × 2, 3 chuyển vào trang riêng | ✅ | tìm kiếm, Copilot đóng theo |
| C × 6 hàng của bảng dữ liệu | 🔧 | kéo hàng ra ngoài bảng thì hàng lấy quyền chỗ mới mà vẫn nằm trong bảng → nay chặn; cũng chặn kéo trang thường vào trong bảng |
| F × lịch sử phiên bản | 🔧 | khôi phục chỉ ghi kho thời gian thực nên trình soạn thảo không thấy gì đổi; bản chụp chỉ có chữ → nay mỗi phiên bản giữ bản chụp đầy đủ khối (kiểu, thuộc tính, cha con) và khôi phục dựng lại `page_blocks` (`ket_hop_sua_cung_luc.rs`) |
| F × hai kho nội dung | 🔧 | sửa qua kênh thời gian thực không tới trình soạn thảo/tìm kiếm, và ngược lại → nay chép hai chiều, giữ kiểu khối (`collab/mirror.rs`) |
| F × 2, 3 vừa sửa xong tìm kiếm, Copilot | 🔧 | chỉ mục giữ 60 giây nên chữ mới chưa tìm thấy → nay dựng lại ngay khi nội dung đổi (dấu `pages.updated_at`, di trú 0028) |
| Giao diện × đổi quyền chung | 🔧 | thanh bên không chuyển trang giữa "Không gian chung" và "Riêng tư" → nay đọc lại cây |
| Giao diện × đang sửa thì trang bị xoá / bị thu quyền | 🔧 | chỉ báo "Lỗi lưu" → nay nói rõ lý do và nhắc chép phần vừa gõ |
| F × hai người cùng mở một trang trong trình soạn thảo | 🔧 | **mất chữ**: sau lần tự lưu đầu, mốc lưu của người này thành cả trang máy chủ (gồm chữ người kia mà màn hình chưa hiện), nên lần lưu sau xoá đoạn người kia thêm và đổi ngược chữ người kia sửa → nay mốc là đúng những gì người đó thấy; khối người khác vừa xoá mà mình đang sửa thì giữ chữ của mình (`pageSync.test.ts`) |
| F × thấy chữ của người cùng mở trang | 🔧 | phải mở lại trang mới thấy → nay khi người khác lưu, trình soạn thảo kéo bản mới về lúc rảnh tay, giữ con trỏ (~1 giây; kiểm bằng hai tài khoản trên trình duyệt) |
| F × AI chèn chữ | 🔧 | chữ AI chèn lên **đầu** trang và không vào lịch sử phiên bản → nay nối cuối trang, vào lịch sử, tới người đang mở (`ket_hop_con_lai.rs`) |
| F × đồng bộ ngoại tuyến, đường sửa khối cũ (API/MCP) | 🔧 | không vào lịch sử, không tới người đang mở → nay đi qua cùng một hàm "nội dung vừa đổi" |
| D × 7 duyệt tài liệu | ✅ | trang vào thùng rác thì yêu cầu duyệt ẩn và không duyệt được; khôi phục thì quay lại |
| A × 7 người duyệt rời không gian | ✅ | yêu cầu ẩn khỏi người đó, người gửi rút được để gửi người khác |
| D × 9 xuất tệp trang trong thùng rác | 🔧 | vẫn xuất được (cả qua API token) → nay mọi đường kiểm quyền (`authorize`) coi trang trong thùng rác là không có; chỉ khôi phục/xoá hẳn và xem hàng đã xoá của bảng mới chạm tới được |
| A × 10, D × 10 API token | ✅ | chủ token rời không gian hay trang vào thùng rác thì token không đọc được |
| E × 1, 2, 6 tạo từ mẫu, hàng bảng dữ liệu | ✅ | trang mới hiện ngay cho thành viên khác, tìm thấy ngay; mẫu không lẫn vào tìm kiếm |
| B × 8 trang riêng tư đã xuất bản ra web | ✅ theo thiết kế | xuất bản là lựa chọn riêng (như Notion "Share to web"): đổi quyền trong không gian không gỡ liên kết công khai |
| Cùng sửa từng phím như Google Docs | ⬜ để sau | hiện thấy chữ người kia sau mỗi lần họ lưu (~1 giây). Từng phím cần nối trình soạn thảo vào tài liệu Yjs — để dành, không còn mất chữ |
