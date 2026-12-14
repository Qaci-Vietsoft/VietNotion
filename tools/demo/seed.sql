-- Dữ liệu mẫu để demo VietNotion. Chạy sau `migrate up` trên một cơ sở dữ liệu trống,
-- rồi chạy tiếp templates.sql (bộ mẫu trang, sinh từ templates.py).
--
-- Tài khoản: đăng nhập ở chế độ phát triển chỉ cần gõ tên, máy chủ tự thêm tiền tố `dev:`.
-- Gõ "An" để vào với vai trò quản trị; "Bình" và "Chi" là thành viên, dùng để thử chia sẻ quyền.

INSERT INTO users(subject) VALUES ('dev:An'), ('dev:Bình'), ('dev:Chi');

INSERT INTO workspaces(name) VALUES
    ('Công ty VietSoft'), ('Nhóm sản phẩm'), ('Ghi chép của An');

INSERT INTO workspace_members VALUES
    (1,1,'admin'), (1,2,'member'), (1,3,'member'),
    (2,1,'admin'), (2,2,'member'),
    (3,1,'admin');

-- Trang gốc của mỗi không gian; trigger cấp quyền chủ cho người tạo.
INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by,is_template) VALUES
    (1,NULL,'Bắt đầu ở đây',           true, 1,false),  -- 1
    (1,NULL,'Sổ tay nhân viên',        true, 1,false),  -- 2
    (1,NULL,'Quy trình',               true, 1,false),  -- 3
    (1,NULL,'Mẫu dùng chung',          true, 1,false),  -- 4
    (2,NULL,'Lộ trình sản phẩm',       true, 1,false),  -- 5
    (2,NULL,'Biên bản họp tuần',       true, 1,false),  -- 6
    (3,NULL,'Việc cần làm trong tuần', true, 1,false);  -- 7

INSERT INTO pages(workspace_id,parent_id,title,inherit_permissions,created_by,is_template) VALUES
    (1,2,'Ngày đầu đi làm',       true,1,false),  -- 8
    (1,2,'Chế độ và phúc lợi',    true,1,false),  -- 9
    (1,3,'Quy trình nghỉ phép',   true,1,false),  -- 10
    (1,3,'Quy trình xin thiết bị',true,1,false),  -- 11
    -- Trang lương đặt quyền riêng, để demo được chỗ cắt thừa hưởng.
    (1,2,'Thang lương (hạn chế)', false,1,false); -- 12

  -- 17

INSERT INTO page_blocks(page_id,content,block_type,position,props) VALUES
-- 1. Trang mở đầu: VietNotion là gì, làm được gì, dùng thế nào.
(1,'# VietNotion là gì','heading',1,'{"level":1}'),
(1,'Nơi cả công ty viết, lưu và tìm lại tri thức của mình: sổ tay, quy trình, tài liệu kỹ thuật, biên bản họp. Mọi nội dung lưu dưới dạng Markdown nên không bị khoá trong một định dạng riêng, và tìm kiếm chạy thẳng trên chính nội dung đó.','paragraph',2,'{}'),
(1,'Dữ liệu đặt trên máy chủ của tổ chức. Trước khi gửi bất cứ đoạn nào tới mô hình ngôn ngữ, phần che định danh thay số căn cước, số điện thoại, mã số thuế bằng chỗ giữ, rồi khôi phục lại ở bản trả về.','callout',3,'{"level":"note"}'),
(1,'## Làm được gì','heading',4,'{"level":2}'),
(1,'- Soạn theo khối: gõ dấu gạch chéo để chèn tiêu đề, danh sách, bảng, mã, công thức toán, sơ đồ Mermaid, khung viết tay','bulleted_list',5,'{}'),
(1,'- Trang lồng trong trang, không giới hạn số cấp; liên kết giữa các trang và xem liên kết ngược','bulleted_list',6,'{}'),
(1,'- Chia sẻ theo từng trang với bốn vai trò: xem, nhận xét, sửa, quản lý; trang con thừa hưởng quyền của trang cha','bulleted_list',7,'{}'),
(1,'- Tìm toàn văn không dấu, gõ "quy trinh nghi phep" vẫn ra "Quy trình nghỉ phép"','bulleted_list',8,'{}'),
(1,'- Lịch sử phiên bản và khôi phục; nhập từ Notion, Word, Markdown, CSV; xuất ra PDF, Markdown, HTML','bulleted_list',9,'{}'),
(1,'- Trợ lý AI viết tiếp, tóm tắt, dịch ngay trong trang, và cho xem đúng phần đã gửi đi','bulleted_list',10,'{}'),
(1,'## Dùng thế nào','heading',11,'{"level":2}'),
(1,'- Bấm vào một trang ở cột bên trái để mở, hoặc bấm dấu cộng để tạo trang mới','bulleted_list',12,'{}'),
(1,'- Trong trang, gõ dấu gạch chéo để mở danh sách khối chèn được','bulleted_list',13,'{}'),
(1,'- Bấm "Thư viện mẫu" để bắt đầu từ một mẫu có sẵn; bấm "Chia sẻ" để cấp quyền cho người khác','bulleted_list',14,'{}'),
(1,'- Đổi không gian làm việc ở ô chọn phía trên cột trái','bulleted_list',15,'{}'),
(1,'---','divider',16,'{}'),
(1,'Thử ngay: mở trang "Thang lương (hạn chế)" rồi bấm Chia sẻ, sẽ thấy trang đó đã đặt quyền riêng chứ không thừa hưởng từ "Sổ tay nhân viên".','quote',17,'{}'),

-- 2. Sổ tay nhân viên
(2,'Những điều cần biết khi làm việc tại VietSoft. Trang này mọi thành viên đều đọc được.','paragraph',2,'{}'),
(2,'- Ngày đầu đi làm','bulleted_list',3,'{}'),
(2,'- Chế độ và phúc lợi','bulleted_list',4,'{}'),

(8,'- Nhận máy và tài khoản từ bộ phận kỹ thuật','todo',2,'{"checked":false}'),
(8,'- Đọc sổ tay nhân viên và ký xác nhận','todo',3,'{"checked":false}'),
(8,'- Gặp người hướng dẫn, thống nhất mục tiêu tháng đầu','todo',4,'{"checked":false}'),
(8,'- Vào các kênh trao đổi của nhóm','todo',5,'{"checked":false}'),

(9,'| Khoản | Mức | Ghi chú |','table',2,'{"row":0}'),
(9,'| --- | --- | --- |','table',3,'{"separator":true}'),
(9,'| Nghỉ phép năm | 12 ngày | Cộng thêm 1 ngày sau mỗi 5 năm |','table',4,'{"row":1}'),
(9,'| Bảo hiểm sức khoẻ | Gói cơ bản | Đăng ký trong 30 ngày đầu |','table',5,'{"row":2}'),
(9,'| Hỗ trợ học tập | 5 triệu một năm | Cần quản lý duyệt trước |','table',6,'{"row":3}'),

(12,'Trang này đặt quyền riêng, không thừa hưởng quyền của "Sổ tay nhân viên". Dùng để thử tính năng chia sẻ.','callout',2,'{"level":"warning"}'),
(12,'| Bậc | Khoảng lương |','table',3,'{"row":0}'),
(12,'| --- | --- |','table',4,'{"separator":true}'),
(12,'| Kỹ sư 1 | 15 đến 22 triệu |','table',5,'{"row":1}'),
(12,'| Kỹ sư 2 | 22 đến 35 triệu |','table',6,'{"row":2}'),

-- 3. Quy trình
(3,'Các quy trình đã chuẩn hoá. Mỗi quy trình một trang con.','paragraph',2,'{}'),

(10,'- Gửi yêu cầu trước ít nhất 3 ngày làm việc','numbered_list',2,'{"index":1}'),
(10,'- Quản lý trực tiếp duyệt trong 1 ngày làm việc','numbered_list',3,'{"index":1}'),
(10,'- Bàn giao công việc cho người thay thế','numbered_list',4,'{"index":1}'),
(10,'- Nhân sự ghi nhận vào bảng theo dõi','numbered_list',5,'{"index":1}'),
(10,'Nghỉ đột xuất vì ốm thì báo trong ngày, bổ sung giấy tờ sau.','quote',6,'{}'),

(11,'- Điền phiếu đề nghị, nêu rõ lý do và cấu hình cần','numbered_list',2,'{"index":1}'),
(11,'- Quản lý nhóm xác nhận nhu cầu','numbered_list',3,'{"index":1}'),
(11,'- Bộ phận kỹ thuật kiểm tra kho trước khi mua mới','numbered_list',4,'{"index":1}'),

-- 4. Nơi chứa mẫu
(4,'Các trang dưới đây đã được đánh dấu làm mẫu, hiện ra trong Thư viện mẫu ở thanh bên.','paragraph',2,'{}'),

-- 5. Lộ trình sản phẩm
(5,'## Quý 1','heading',2,'{"level":2}'),
(5,'- Hoàn thiện chia sẻ và phân quyền theo trang','todo',3,'{"checked":false}'),
(5,'- Bình luận, nhắc tên, thông báo','todo',4,'{"checked":false}'),
(5,'- Giao diện cơ sở dữ liệu: bảng và Kanban','todo',5,'{"checked":false}'),
(5,'## Quý 2','heading',6,'{"level":2}'),
(5,'- Hỏi đáp toàn không gian có dẫn nguồn, lọc theo quyền','todo',7,'{"checked":false}'),
(5,'- Đăng nhập một lần cho doanh nghiệp','todo',8,'{"checked":false}'),
(5,'Ưu tiên theo nguyên tắc: làm xong nhóm điều kiện trước, nhóm lợi thế sau.','quote',9,'{}'),

-- 6. Biên bản họp tuần
(6,'Thời gian: 11/12/2026. Có mặt: An, Bình.','paragraph',2,'{}'),
(6,'## Quyết định','heading',3,'{"level":2}'),
(6,'- Chọn hướng doanh nghiệp và chia sẻ làm trọng tâm','bulleted_list',4,'{}'),
(6,'- Markdown là dạng gốc của mọi nội dung, tìm kiếm chạy trên Markdown','bulleted_list',5,'{}'),
(6,'## Việc sau họp','heading',6,'{"level":2}'),
(6,'- An: tra tính năng trả phí của Notion, Obsidian, OneNote','todo',7,'{"checked":false}'),
(6,'- An: làm giao diện chia sẻ quyền','todo',8,'{"checked":false}'),

-- 7. Ghi chép cá nhân
(7,'- Viết báo cáo ngày','todo',2,'{"checked":false}'),
(7,'- Đọc lại đặc tả phần quyền','todo',3,'{"checked":false}'),
(7,'- Chuẩn bị demo cho mentor','todo',4,'{"checked":false}');

-- Liên kết giữa trang, để bảng liên kết ngược có cái mà hiện.
INSERT INTO page_links VALUES (1,2),(1,3),(2,8),(2,9),(3,10),(3,11),(6,5);

-- Chia sẻ sẵn vài quyền để màn hình Chia sẻ không trống trơn.
INSERT INTO page_permissions VALUES
    (2,2,'editor'),   -- Bình sửa được Sổ tay nhân viên, và cả trang con nhờ thừa hưởng
    (3,3,'viewer'),   -- Chi chỉ đọc Quy trình
    (12,2,'viewer');  -- Bình chỉ đọc Thang lương, dù ở trang cha là quyền sửa
