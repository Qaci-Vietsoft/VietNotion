# Tasks

Mỗi `#### Scenario:` trong `specs/` phải có một bài kiểm tự động mang tên dẫn chiếu tới
capability và scenario đó. Nhóm cuối chỉ dành cho kiểm tích hợp toàn hệ, không phải chỗ dồn
test của các nhóm trước.

Đợt MVP. Làm xong hết đợt này rồi mới mở `build-beta`.


## 1. Khung dự án chạy được

- [x] 1.1 Dựng server Rust với axum phục vụ một trang tĩnh và `/api/health`, kiểm bằng `cargo run` rồi gọi `/api/health` trả 200
- [x] 1.2 Thêm PostgreSQL bằng docker compose chỉ nghe trên 127.0.0.1, kiểm bằng `docker compose up` rồi kết nối được từ server
- [x] 1.3 Thêm công cụ di trú lược đồ và một di trú rỗng đầu tiên, kiểm bằng chạy di trú lên và lùi lại đều sạch
- [x] 1.4 Dựng chạy kiểm tự động trong CI với `cargo test` và `cargo clippy`, kiểm bằng CI chạy xanh trên một pull request thử
- [x] 1.5 Viết `README` nêu cách chạy toàn bộ ở máy cá nhân, kiểm bằng một người chưa từng chạy làm theo đúng tài liệu mà lên được


## 2. Tài khoản, không gian và phân quyền

- [x] 2.1 Dựng lược đồ người dùng, phiên, không gian và thành viên, kiểm bằng test di trú và test ghi đọc
- [x] 2.2 Dựng ranh giới xác thực có thể thay nhà cung cấp, kèm một nhà cung cấp chỉ dùng khi phát triển, kiểm bằng test đăng nhập và đăng xuất qua ranh giới đó
- [x] 2.3 Dựng lược đồ trang và phân quyền theo trang có kế thừa từ trang cha, kiểm bằng test cho từng tổ hợp kế thừa và đặt riêng
- [x] 2.4 Viết hàm kiểm quyền dùng chung, kiểm bằng test bảng quyết định phủ bốn vai trò và trường hợp không phải thành viên
- [x] 2.5 Bắt mọi đường đọc ghi đi qua hàm kiểm quyền, kiểm bằng một test duyệt mọi đường dẫn API và fail khi có đường không gọi hàm đó
- [x] 2.6 Viết test cho mọi scenario của `collaboration/workspaces-permissions`, kiểm bằng toàn bộ test nhóm này chạy xanh trên cơ sở dữ liệu thật


## 3. Trang, khối và kho tệp

- [ ] 3.1 Dựng cây trang với trang cha và lấy cây con, kiểm bằng test scenario của `pages/page-tree` về lồng sâu và lấy cả cây
- [ ] 3.2 Chặn chu trình khi chuyển trang kể cả khi hai yêu cầu đến đồng thời, kiểm bằng test hai yêu cầu chạy song song
- [ ] 3.3 Làm thùng rác theo cả cây và khôi phục, kiểm bằng test phủ cả trường hợp trang cha cũ đã mất
- [ ] 3.4 Dựng mô hình khối có định danh bền và thứ tự ổn định, kiểm bằng test scenario của `pages/block-editor`
- [ ] 3.5 Dựng kho tệp và đường lấy tệp có kiểm quyền theo trang, kiểm bằng test người không có quyền xem trang bị từ chối lấy tệp
- [ ] 3.6 Viết tài liệu mô hình dữ liệu trang và khối, kiểm bằng tài liệu khớp với lược đồ đang chạy


## 4. Soạn thảo trên trình duyệt

- [ ] 4.1 Dựng ứng dụng web và trình soạn thảo khối, kiểm bằng mở được một trang và gõ chữ lưu lại sau khi tải lại
- [ ] 4.2 Làm lệnh gạch chéo có lọc không dấu và chọn bằng bàn phím, kiểm bằng test scenario của `pages/block-input` về lệnh
- [ ] 4.3 Làm kéo thả khối, kiểm bằng test kéo khối tới vị trí mới và test thả ra ngoài vùng hợp lệ
- [ ] 4.4 Làm gõ tắt và dán Markdown nhiều dòng, kiểm bằng test cho từng ký hiệu và test dán tài liệu nhiều loại khối
- [ ] 4.5 Bảo đảm không vỡ bộ gõ Telex và VNI, kiểm bằng test giả lập chuỗi sự kiện ghép chữ và một lượt thử tay với bộ gõ thật
- [ ] 4.6 Làm các kiểu khối còn lại gồm ảnh và bảng, kiểm bằng test cho từng kiểu khối trong `pages/block-editor`


## 5. Liên kết, mẫu trang và nhúng

- [ ] 5.1 Làm liên kết trang theo định danh và danh sách liên kết ngược lọc theo quyền, kiểm bằng test scenario của `pages/page-links`
- [ ] 5.2 Làm sao chép cây trang có sửa liên kết nội bộ, kiểm bằng test liên kết trong cây trỏ vào bản sao còn liên kết ra ngoài giữ nguyên
- [ ] 5.3 Làm mẫu trang và tạo trang từ mẫu có điền ngày và người tạo, kiểm bằng test scenario của `pages/templates`
- [ ] 5.4 Làm lấy thông tin xem trước của liên kết ngoài, kiểm bằng test có máy chủ giả trả siêu dữ liệu và test máy chủ không phản hồi
- [ ] 5.5 Chặn truy cập mạng nội bộ khi lấy xem trước, kiểm bằng test tích hợp thật phủ cả ba scenario gồm chuyển hướng và tên miền phân giải ra địa chỉ nội bộ
- [ ] 5.6 Làm nhúng khung tương tác giới hạn quyền theo danh sách cho phép, kiểm bằng test nguồn trong và ngoài danh sách


## 6. Cộng tác thời gian thực, nhận xét và lịch sử

- [ ] 6.1 Dựng đồng bộ CRDT cho nội dung khối qua WebSocket, kiểm bằng test hai máy khách cùng sửa rồi hội tụ về một nội dung
- [ ] 6.2 Làm hội tụ sau khi mất mạng, kiểm bằng test ngắt kết nối, sửa tiếp, rồi nối lại
- [ ] 6.3 Hiện con trỏ và vùng chọn của người khác, kiểm bằng test con trỏ xuất hiện và biến mất khi người kia rời trang
- [ ] 6.4 Ngắt kết nối ngay khi mất quyền, kiểm bằng test tích hợp thu hồi quyền giữa lúc đang sửa
- [ ] 6.5 Không vẽ lại vùng đang soạn khi bộ gõ đang ghép chữ, kiểm bằng test thay đổi từ người khác tới giữa lúc ghép chữ
- [ ] 6.6 Làm nhận xét neo theo đoạn văn và giải quyết nhận xét, kiểm bằng test neo còn đúng sau khi chèn và xóa nội dung xung quanh
- [ ] 6.7 Làm nhắc tên chỉ gợi ý người có quyền xem, kiểm bằng test gợi ý và test chặn ở đường API
- [ ] 6.8 Dựng hàng đợi thông báo không gửi trùng, kiểm bằng test chạy lại tiến trình gửi mà người nhận chỉ nhận một lần
- [ ] 6.9 Làm lịch sử phiên bản theo đợt sửa và khác biệt theo khối, kiểm bằng test scenario của `collaboration/version-history`
- [ ] 6.10 Làm khôi phục tạo phiên bản mới, kiểm bằng test khôi phục rồi quay lại được nội dung trước khi khôi phục


## 7. Bảng dữ liệu, chế độ xem bảng và kanban

- [ ] 7.1 Dựng bảng dữ liệu với mỗi hàng là một trang và cột có kiểu, kiểm bằng test mở hàng như một trang và test xóa khôi phục
- [ ] 7.2 Kiểm kiểu ở server và chặn ghi sai kiểu qua API, kiểm bằng test ghi chữ vào cột số bị từ chối
- [ ] 7.3 Làm đổi kiểu cột có báo trước giá trị sẽ mất, kiểm bằng test liệt kê đúng ô sẽ mất và test hủy thì không đổi gì
- [ ] 7.4 Làm các chế độ xem dùng chung dữ liệu với cấu hình riêng, kiểm bằng test sửa ở chế độ này thấy ở chế độ kia
- [ ] 7.5 Làm lọc AND và OR lồng nhau chạy ở server, kiểm bằng test biểu thức lồng và test hàng ngoài quyền không lọt
- [ ] 7.6 Làm sắp xếp đúng thứ tự chữ cái tiếng Việt và ô trống xếp cuối, kiểm bằng test thứ tự An, Ân, Bình, Đức và test hai cách viết Unicode
- [ ] 7.7 Làm nhóm theo giá trị cột và phân trang theo con trỏ, kiểm bằng test không lặp không sót khi dữ liệu đổi giữa hai trang


## 8. Tìm kiếm theo từ khóa

- [ ] 8.1 Dựng chỉ mục từ khóa với bộ tách từ tiếng Việt bỏ dấu và trường có dấu riêng, kiểm bằng test truy vấn không dấu ra tài liệu có dấu
- [ ] 8.2 Ưu tiên khớp đúng dấu khi truy vấn có dấu, kiểm bằng test thứ hạng của "Hà Nội" so với "Ha Noi"
- [ ] 8.3 Áp lọc quyền trước bước truy xuất, kiểm bằng test tài liệu ngoài quyền không lọt vào kết quả lẫn số đếm
- [ ] 8.4 Cập nhật chỉ mục trong 60 giây sau khi sửa, kiểm bằng test gõ từ hiếm rồi tìm lại và test trang vào thùng rác biến mất khỏi kết quả


## 9. Nhập, xuất và dùng ngoại tuyến

- [ ] 9.1 Dựng tiến trình nền nhập tệp có theo dõi tiến độ, kiểm bằng test đóng trình duyệt giữa chừng mà việc nhập vẫn xong
- [ ] 9.2 Làm nhập từ Notion, Word và Markdown về cấu trúc khối, kiểm bằng test giữ cấu trúc trang lồng nhau và test các loại khối
- [ ] 9.3 Làm nhập CSV có đoán kiểu cột và xem trước, kiểm bằng test số điện thoại không mất số 0 ở đầu và test hủy thì không tạo hàng
- [ ] 9.4 Chặn tệp nén độc hại, kiểm bằng test đường dẫn thoát thư mục và test tệp giãn nở quá lớn
- [ ] 9.5 Báo phần không chuyển được, kiểm bằng test nhập tệp có nội dung chưa hỗ trợ mà phần còn lại vẫn vào
- [ ] 9.6 Làm xuất Markdown và HTML từ cấu trúc khối, kiểm bằng test cây trang giữ đúng thứ tự và cấp
- [ ] 9.7 Làm xuất PDF có nhúng phông tiếng Việt, kiểm bằng test mở tệp kết quả trên máy không cài phông mà chữ đủ dấu
- [ ] 9.8 Lọc theo quyền người xuất, kiểm bằng test cây có trang bị giới hạn không lọt vào tệp kết quả
- [ ] 9.9 Làm chạy ngoại tuyến và hàng đợi thay đổi bền qua các lần mở lại, kiểm bằng test ngắt mạng, sửa, đóng mở, rồi đồng bộ
- [ ] 9.10 Kiểm lại quyền ở server với mọi thay đổi làm ngoại tuyến, kiểm bằng test mất quyền trong lúc ngoại tuyến thì thay đổi bị từ chối


## 10. PII Shield và viết trong trang

- [x] 10.1 Dựng bộ dữ liệu kiểm thử định danh tiếng Việt có nhãn, gồm cả dạng viết biến dạng, kiểm bằng bộ dữ liệu chạy được qua khung đo
- [x] 10.2 Làm chuẩn hóa văn bản và giữ ánh xạ vị trí về bản gốc, kiểm bằng test che rồi khôi phục cho ra văn bản giống hệt bản gốc
- [x] 10.3 Làm khớp mẫu cho căn cước, mã số thuế, bảo hiểm xã hội, số điện thoại và biển số, kiểm bằng test từng loại trên bộ dữ liệu
- [x] 10.4 Thêm bộ nhận dạng cho thư điện tử và tên người, kiểm bằng đo tỉ lệ bắt được trên bộ dữ liệu
- [ ] 10.5 Thêm mô hình nhỏ chạy tại chỗ cho đoạn không chắc, kiểm bằng test số đọc bằng chữ, dãy số bị tách và tên viết không dấu
- [x] 10.6 Làm chỗ giữ nhất quán theo phiên và bảng ánh xạ chỉ nằm trong bộ nhớ, kiểm bằng test cùng tên ra cùng chỗ giữ và test bảng bị xóa khi hết phiên
- [x] 10.7 Làm khôi phục ở đầu ra và bỏ qua chỗ giữ do mô hình bịa, kiểm bằng test chỗ giữ lạ không làm lộ giá trị nào
- [x] 10.8 Dừng hẳn yêu cầu khi lớp che lỗi, kiểm bằng test tích hợp làm hỏng một thành phần rồi xác nhận không byte nào rời hệ thống
- [ ] 10.9 Dựng gateway gọi mô hình bắt buộc đi qua lớp che, kiểm bằng test fail khi có đường gọi mô hình không qua gateway
- [x] 10.10 Báo cáo tỉ lệ lọt, chất lượng sau khi che và độ trễ thêm vào, kiểm bằng báo cáo sinh ra từ bộ dữ liệu kiểm thử theo từng loại định danh
- [ ] 10.11 Làm viết, tóm tắt và dịch trong trang có xem trước, kiểm bằng test từ chối thì trang không đổi và test chèn hoàn tác được


## 11. Khối công thức và khối mã

- [ ] 11.1 Dựng khối công thức LaTeX, lưu nguyên văn chứ không lưu ảnh, kiểm bằng xuất Markdown ra đúng nguyên văn
- [ ] 11.2 Cho chèn công thức trong dòng văn, kiểm bằng gõ Telex ngay sau công thức mà dấu vẫn đúng
- [ ] 11.3 Dựng khối mã có tô màu cú pháp và tắt phím tắt Markdown bên trong, kiểm bằng gõ `**text**` trong khối mà không thành in đậm
- [ ] 11.4 Thêm nút sao chép cả khối mã, kiểm bằng dán ra ngoài giữ nguyên thụt đầu dòng


## 12. Tích hợp F-Eco

- [ ] 12.1 Lấy tài liệu tích hợp F-Eco gồm hỗ trợ OIDC, chuẩn F-Launcher và API trung tâm thông báo, kiểm bằng có tài liệu trong tay và ghi lại điều kiện nghiệm thu từng phần
- [ ] 12.2 Thay nhà cung cấp xác thực tạm bằng đăng nhập F-Eco qua OIDC có PKCE, kiểm bằng test luồng ủy quyền trọn vẹn với máy chủ ủy quyền giả
- [ ] 12.3 Gắn tài khoản theo định danh F-Eco bền vững, kiểm bằng test đổi địa chỉ thư ở F-Eco vẫn vào đúng tài khoản cũ
- [ ] 12.4 Chấm dứt phiên khi tài khoản F-Eco bị khóa, kiểm bằng test phiên đang mở bị cắt và đăng nhập lại bị từ chối
- [ ] 12.5 Khai báo phiên bản theo chuẩn F-Launcher, kiểm bằng F-Launcher nhận ra và cập nhật được một bản phát hành thử
- [ ] 12.6 Dựng bản di động từ cùng mã nguồn với bản web, kiểm bằng một tính năng thêm một lần mà có ở cả hai bản
- [ ] 12.7 Từ chối dữ liệu của bản mới hơn khi đang chạy bản cũ, kiểm bằng test bản cũ gặp dữ liệu bản mới thì yêu cầu cập nhật
- [ ] 12.8 Đẩy thông báo sang trung tâm thông báo F-Eco không gửi trùng và tắt được theo loại, kiểm bằng test cho từng scenario của `f-eco/notifications`


## 13. Nghiệm thu đợt MVP

- [x] 13.1 Rà soát mọi scenario trong `specs/` có bài kiểm tương ứng, kiểm bằng một script đối chiếu danh sách scenario với danh sách test và fail khi thiếu
- [ ] 13.2 Chạy kiểm phân quyền xuyên suốt trên hệ thật, kiểm bằng một người không có quyền thử đủ mọi đường và không đường nào lộ gì
- [ ] 13.3 Chạy kiểm che định danh đầu cuối trên hệ thật, kiểm bằng bắt toàn bộ lưu lượng ra ngoài và xác nhận không có định danh nào trong đó
- [ ] 13.4 Chọn nơi chạy thật rồi triển khai kèm sao lưu, kiểm bằng khôi phục từ bản sao lưu lên một máy trống mà dữ liệu đủ
- [ ] 13.5 Chạy thử với một nhóm người dùng thật trên không gian riêng, kiểm bằng họ làm trọn một việc có thật từ đầu đến cuối mà không cần hỏi
- [ ] 13.6 Dựng và chạy bộ kiểm thử UI/UX trên trình duyệt thật (luồng tương tác, bộ gõ Telex/VNI, đa kích thước màn hình, không lỗi console) kèm bằng chứng chạy thật
- [ ] 13.7 Khóa cổng CI/CD phát hành từ nhánh `main` xanh toàn phần và chạy bộ kiểm thử toàn hệ thống (`tools/verify/verify.py`, hiệu năng P95, sao lưu/khôi phục)
- [ ] 13.8 Thực hiện Red-Teaming tiền production (tấn công đối kháng PII Shield bằng ký tự ẩn/tiêm lệnh và kiểm thử xâm nhập IDOR/SSRF/Zip-Slip/webhook), đạt 0 lỗi Nghiêm trọng/Cao trước khi mở production
