# Daily report — VietNotion

## 12/12/2026

**Việc làm hôm nay:** tra tính năng trả phí của Notion, Obsidian, OneNote và Confluence để chọn cái nên làm — đây là việc thứ ba trong ba việc mentor chốt ngày 11/12 (hai việc còn lại: hướng doanh nghiệp và chia sẻ; Markdown là dạng gốc của mọi nội dung và tìm kiếm chạy trên Markdown). Kết quả viết vào `docs/vietnotion_references.md`. Chưa cài thử app nào, chỉ đọc trang sản phẩm và review.

**Kết luận 1 — phần lớn giới hạn của Notion mà mọi người kể là giới hạn thương mại, không phải giới hạn sản phẩm.** Chặn 5.000 block, 512 MB file, lịch sử 7 ngày, SSO và phân quyền chi tiết khoá sau gói Business 20 USD/người/tháng: đó là cách họ bán gói chứ không phải chỗ họ làm không được. Làm "không giới hạn block" không phải tính năng demo được nên không lấy làm mục tiêu.

**Kết luận 2 — không chọn việc theo "đối thủ còn thiếu gì", mà theo bài toán nghiệp vụ.** Doanh nghiệp mua để giải bốn bài toán: quản lý tài liệu, quản lý tri thức, quản lý công việc, phối hợp giữa nhân viên. Nhóm điều kiện để được coi là nghiêm túc gồm trình soạn thảo, cơ sở dữ liệu, cùng sửa thời gian thực, quyền theo trang — làm xong nhóm này trước. Nhóm lợi thế gồm tìm toàn văn không dấu, hỏi đáp có kiểm soát quyền kèm che định danh, triển khai nội bộ — là thứ chốt được hợp đồng nhưng không phải thứ làm trước.

**Kết luận 3 — đối thủ thật ở Việt Nam là Confluence và SharePoint, không phải Notion hay Obsidian.** Doanh nghiệp đã trả tiền Microsoft 365 là có SharePoint sẵn trong đó, nên câu phải trả lời được là "công ty đã có SharePoint rồi, tại sao còn dùng VietNotion", và câu trả lời phải là tìm kiếm tiếng Việt, dùng AI an toàn trên dữ liệu nội bộ, dữ liệu đặt trong nước. Không phải viết tay, không phải số lượng block.

**Kết luận 4 — khung riêng cho chữ viết tay để nguyên ở đợt GA, không làm nhận dạng chữ.** Bảng feature của nhóm đã xếp dòng này ở đợt GA từ trước và xếp vậy là đúng: theo phân khúc thì công ty phần mềm và ngân hàng đều cần ít, chỉ trường học, viện nghiên cứu và ngành kỹ thuật cần cao, mà hướng mentor chốt là doanh nghiệp. Làm nhận dạng chữ viết tay tiếng Việt còn xé đôi hướng nghiên cứu che định danh đang làm nên không nhận việc đó.

**Cách thay cho nhận dạng chữ:** cho người dùng tự ghi một dòng chú thích cho khung viết tay. Người ta viết tay chủ yếu để vẽ sơ đồ và ghi vắn tắt, nên một dòng người viết tự mô tả ý của hình còn sát hơn là máy đọc từng nét, và không có nguy cơ máy đọc sai. Dòng chú thích đó đi vào Markdown và vào chỉ mục tìm kiếm, nên khung viết tay tìm kiếm được, xuất file ra đọc được, và AI đọc được — mà không phải làm nhận dạng chữ. Việc này khớp luôn hướng mentor chốt là Markdown làm dạng gốc của mọi nội dung và tìm kiếm chạy trên Markdown. Hiện bản xuất đang tự điền một câu cố định "Ghi chép viết tay, N nét" cho mọi khung, nên tìm kiếm không ra được gì có nghĩa; sửa thành dòng chú thích người dùng tự ghi là việc nhỏ.

**Điểm cần mentor quyết 1 — quản lý công việc có thuộc VietNotion hay không.** Giao việc, hạn chót, trạng thái, mức ưu tiên, việc con, phụ thuộc giữa các việc: tìm cả 25 dòng trong bảng feature không có dòng nào phụ trách, cả bảng chỉ nhắc đúng một lần nằm bên trong dòng "Tự động hóa: đổi trạng thái thì giao việc, gửi thông báo" ở đợt Beta. Trong khi đây là một trong bốn bài toán chính của doanh nghiệp.

**Điểm cần mentor quyết 2 — nhóm tính năng để doanh nghiệp đồng ý mua đang trống trong bảng.** Đếm trong bảng feature: nhật ký kiểm toán 0 dòng, sao lưu và phục hồi 0 dòng, đăng nhập một lần SSO 0 dòng, triển khai trên máy chủ của khách 0 dòng, quy trình phê duyệt tài liệu 0 dòng. Chỉ có dòng API và webhook ở đợt Beta thuộc nhóm tích hợp. Nhóm này gần như không ai dùng hằng ngày nhưng là điều kiện bắt buộc để vào doanh nghiệp lớn.

**Điểm cần mentor quyết 3 — mẫu sinh viên lệch với hướng doanh nghiệp.** Dòng Mẫu ở đợt MVP ghi "mẫu sinh viên: ghi chép môn học, đồ án nhóm, kế hoạch học kỳ, biên bản họp". Mẫu sinh viên và khung viết tay đều là tính năng cho trường học, không phải cho doanh nghiệp, nên nếu đối tượng là doanh nghiệp thì hai dòng này thuộc một người mua khác.

**Việc tiếp:** làm giao diện cho quyền theo trang và thành viên không gian — máy chủ đã có sẵn đường API, phần thiếu là giao diện. Một cải chính về tiến độ: dòng "Cùng sửa thời gian thực, con trỏ người khác" là nửa xong, không phải chưa có — máy chủ đã có đường websocket nhưng giao diện chưa nối vào, con trỏ người khác chưa có.

**Độ tin cậy:** giá và danh sách gói của Notion lấy từ trang chính thức. Giới hạn của Obsidian và OneNote chủ yếu từ blog review và blog của đối thủ, không phải tài liệu chính thức; hai điểm chưa xác nhận được là Obsidian cần giấy phép thương mại 50 USD/người/năm và OneNote không hỗ trợ Markdown. Bảng mức đáp ứng nghiệp vụ và thứ tự ưu tiên là đánh giá định tính, không phải khảo sát khách hàng, và các case study của Notion với Atlassian đều do chính nhà cung cấp công bố.

**Chuẩn hoá về một kiểu dữ liệu — đã kiểm, Markdown đang là dạng gốc thật.** Bảng `page_blocks` chỉ có một cột nội dung giữ một dòng Markdown, không có cột ghi loại khối; loại khối được suy ra bằng cách đọc lại chính dòng đó. Nên việc thứ hai mentor chốt ngày 11/12 coi như đã đạt với nội dung văn xuôi, không phải làm lại.

**Vì sao Markdown, nói lại cho đúng đơn vị.** Mentor nói "nhẹ" là đúng nhưng nhẹ ở token chứ không phải nhẹ ở dung lượng đĩa: một tiêu đề viết bằng Markdown tốn khoảng 4 token, viết bằng HTML hay JSON tốn 20 đến 40 token, và chi phí này trả mỗi lần hỏi đáp nhân với số đoạn lấy về, chứ không phải trả một lần lúc lưu. Ba lý do còn lại: mô hình ngôn ngữ đọc Markdown được ngay vì được huấn luyện trên nó; các mức tiêu đề cho sẵn ranh giới cắt đoạn và đường dẫn để dẫn nguồn, đây là thứ hỏi đáp có dẫn nguồn sống bằng; và Markdown so sánh phiên bản theo dòng nên lịch sử phiên bản đọc được.

**Nhưng Markdown không chứa được hết, nên nguyên tắc phải phát biểu chặt hơn.** Ba thứ không thể là Markdown: bảng dữ liệu có kiểu cột, nét viết tay, và trạng thái cùng sửa thời gian thực. Nguyên tắc đúng là: Markdown là dạng gốc của nội dung văn xuôi, còn mọi thứ không phải văn xuôi đều phải có một hình chiếu Markdown để tìm kiếm và hỏi đáp đọc được. Dạng lưu và dạng truy xuất là hai thứ khác nhau.

**Không lưu bảng dữ liệu dưới dạng HTML.** HTML cũng mất kiểu cột y hệt Markdown — một ô ngày tháng trong HTML vẫn chỉ là chuỗi, không có bộ lọc, không có thứ tự sắp, không có nhóm theo trạng thái để dựng Kanban — nên hàng có kiểu cột vẫn phải nằm ở bảng riêng. HTML chỉ đổi được dạng đưa cho mô hình đọc, mà ở đó HTML tốn gấp ba đến năm lần token. Cách chiếu đúng là chiếu theo từng hàng kèm nhãn cột, không chiếu cả bảng thành một khối, vì cắt đoạn giữa bảng sẽ làm các đoạn sau mất hàng tiêu đề và mô hình thấy giá trị mà không biết là cột gì.

**Cùng sửa thời gian thực: phần máy chủ đã xong, làm bằng CRDT.** Máy chủ dùng thư viện yrs, mỗi trang giữ một tài liệu CRDT, và đã có bài kiểm chạy hai máy khách thật mỗi máy giữ bản sao riêng. Không đổi sang cách Google Docs làm: Google Docs dùng operational transformation, cần máy chủ trung tâm xếp thứ tự và yếu đúng ở tình huống máy ngắt mạng lâu rồi nối lại, trong khi dòng Offline của mình là đợt MVP. Phần còn thiếu chỉ là giao diện chưa nối vào đường WebSocket đã có, và chưa vẽ con trỏ người khác.

**Lỗ phát hiện hôm nay: nội dung trong bảng dữ liệu không tìm kiếm được.** Bảng dữ liệu nằm ở nhóm bảng riêng, còn chỉ mục tìm kiếm chỉ đọc nội dung trang, không chỗ nào đánh chỉ mục hàng dữ liệu. Nên một quy trình hay danh sách khách hàng nằm trong bảng thì tìm không ra, và sau này hỏi đáp cũng không thấy. Cách sửa là viết một hàm chiếu mỗi hàng thành một dòng có nhãn cột, đưa từng hàng vào chỉ mục như một đơn vị riêng gắn với trang chứa bảng, rồi hỏi đáp dùng lại đúng hàm chiếu đó.

**Thứ tự bắt buộc, không được làm ngược:** phải nối hàm kiểm quyền chung vào tìm kiếm trước, rồi mới thêm hàng dữ liệu vào chỉ mục. Cải chính so với điều tôi ghi lúc đầu: tìm kiếm đã lọc quyền sẵn rồi, không phải chưa — cả hai đường tìm kiếm đều lấy danh sách trang nhìn thấy được bằng chính hàm kiểm quyền chung trước khi so khớp. Nên việc cần làm không phải là nối quyền vào tìm kiếm, mà là khi đưa hàng dữ liệu vào chỉ mục thì phải cho nó đi qua đúng bộ lọc đang có, gắn theo trang chứa bảng. Làm ngược sẽ mở ra lỗ hở, vì đặc tả yêu cầu người không có quyền xem một trang thì tìm kiếm, hỏi đáp, gọi API và xuất file đều không được trả về nội dung lẫn tiêu đề của trang đó. Việc nối quyền vào tìm kiếm vì vậy thuộc luôn mảng quyền theo trang đang làm.

**Làm xong trong ngày: mảng quyền theo trang, cả máy chủ lẫn giao diện.** Máy chủ trước đó chỉ cấp và thu được quyền chứ không có đường nào đọc ra danh sách, nên không dựng được màn hình; đã bổ sung bốn đường: xem ai đang có quyền gì trên một trang, bật tắt thừa hưởng quyền từ trang cha, xem danh sách thành viên không gian, và thêm thành viên. Giao diện có thêm nút Chia sẻ trong trang, mở ra màn hình nói rõ trang đang thừa hưởng quyền từ trang cha hay đã đặt quyền riêng, liệt kê người có quyền kèm ô đổi vai trò trong bốn mức xem, nhận xét, sửa, quản lý, nút thu quyền, và ô chọn người trong không gian để chia sẻ thêm.

**Một chỗ dễ hỏng đã xử lý và có bài kiểm riêng:** khi người dùng cắt thừa hưởng để đặt quyền riêng cho một trang, máy chủ chụp lại toàn bộ quyền đang có hiệu lực thành cấp quyền riêng của trang đó trước khi cắt. Không làm bước này thì mọi người chỉ có quyền nhờ trang cha sẽ mất quyền ngay lúc bấm, kể cả chính người vừa bấm, và trang thành không ai mở được nữa.

**Kiểm chứng:** bộ xác minh bốn tầng của dự án chạy đủ chín hạng mục đều đạt, trong đó cargo test toàn bộ 292 bài không bài nào hỏng, clippy không cảnh báo, kiểm tra đặc tả OpenSpec 38 mục đều đạt, migration chạy sạch trên PostgreSQL thật, và máy chủ chạy thật trả về trạng thái tốt. Riêng mảng quyền có bảy bài kiểm mức API mới viết chạy trên PostgreSQL thật, và sáu bài kiểm giao diện.

**Tiến độ tính theo giao diện người dùng bấm được: khoảng 56%, tăng từ 54% đầu ngày.** Dòng Cùng sửa thời gian thực, con trỏ người khác, quyền theo trang hiện mới xong nửa phần quyền; phần con trỏ người khác vẫn chưa có giao diện dù máy chủ đã chạy được.

**Lưu ý chưa xử lý:** đường thêm thành viên nhận định danh thô của tầng xác thực, ở chế độ phát triển là dev kèm tên, nên người dùng gõ tay thì không đoán ra được. Màn hình hiện né bằng cách cho chọn từ danh sách thành viên sẵn có, nhưng khi làm phần mời người mới vào không gian thì phải sửa lại đường này.

**Hai trở ngại môi trường gặp trong ngày, đã vòng qua được, nhưng nên sửa gốc:** trình biên dịch Rust không liên kết được vì bộ công cụ dòng lệnh của macOS cũ hơn SDK đi kèm, tạm trỏ sang SDK cũ hơn để build; và máy không còn node nên phải tải một bản riêng về thư mục tạm để chạy được phần giao diện.

**Rà lỗi giao diện theo phản hồi khi dùng thử demo: kiểm từng nút một, sửa xong bảy lỗi.** Dựng một máy chủ và cơ sở dữ liệu riêng để kiểm, không đụng vào bản demo đang dùng; với mỗi nút thì bấm thật trong trình duyệt rồi xem có gọi máy chủ, mở hộp thoại hay đổi màn hình không, kèm một nút đối chứng không làm gì để chắc cách kiểm không chấm nhầm. Kết quả: các nút trên trang, trong thanh bên và trong sáu hộp thoại đều chạy; tìm ra bảy lỗi dưới đây, đã sửa và kiểm lại từng lỗi trong trình duyệt thật.

**Lỗi 1, nghiêm trọng — đổi người dùng thì người sau thấy cây trang của người trước.** Bấm Thoát rồi người khác đăng nhập trên cùng trình duyệt thì thanh bên vẫn giữ nguyên cây trang của người trước, kể cả tiêu đề những trang người sau không có quyền như Thang lương. Máy chủ vẫn lọc đúng, lỗi nằm ở chỗ giao diện chỉ xoá phiên mà không xoá dữ liệu đang hiện. Đã sửa: Thoát giờ xoá sạch mọi thứ của người trước.

**Lỗi 2, nghiêm trọng — giao diện không biết người dùng có quyền gì trên trang.** Người chỉ có quyền xem vẫn gõ được vào trang và thấy đủ nút Lưu, Trợ lý AI, Nhập tệp, Chia sẻ, Đánh dấu làm mẫu; bấm cái nào cũng bị máy chủ từ chối. Tệ hơn, chỉ cần mở một trang nhập từ Notion là đã hiện lỗi đỏ Không đủ quyền và Lỗi lưu dù chưa bấm gì. Đã sửa: giao diện hỏi vai trò của người đang xem, người chỉ xem thì trang khoá lại, ghi rõ Chỉ xem, và chỉ còn các nút xuất tệp với xem lịch sử; nút Chia sẻ chỉ hiện cho người có quyền quản lý.

**Lỗi 3 — mở trang để xem cũng tự ghi vào cơ sở dữ liệu.** Lúc nạp trang, app coi chính lần nạp đó là một lần người dùng sửa nên tự lưu. Đã sửa, kiểm lại mở cả mười lăm trang không trang nào ghi, còn khi người có quyền sửa gõ thật thì vẫn tự lưu đúng.

**Lỗi 4 — danh sách lệnh gõ dấu gạch chéo không cuộn theo phím mũi tên.** Đây là lỗi anh báo: bấm mũi tên xuống quá mục thứ sáu thì vệt chọn chạy ra ngoài danh sách mà danh sách đứng yên. Đã sửa, bấm xuống hết mười tám mục thì mục đang chọn luôn nằm trong khung.

**Lỗi 5 — ô chọn trang để liên kết không tìm được khi gõ không dấu.** Gõ quy trinh không ra Quy trình nghỉ phép, trong khi ô tìm kiếm chính hứa gõ không dấu cũng được. Đã sửa, và so khớp theo từng từ nên gõ mau bao cao cũng ra Mẫu: Báo cáo tuần.

**Lỗi 6 — trong hộp Chia sẻ, giao diện cho người dùng tự đổi hoặc tự thu quyền của chính mình.** Máy chủ cấm việc này là đúng, để chủ trang không tự khoá mình ra ngoài, nhưng giao diện vẫn bày nút ra rồi báo Dữ liệu không hợp lệ. Đã sửa: dòng của chính mình chỉ ghi chữ kèm chữ bạn, không có nút.

**Lỗi 7 — nút thêm trang con và bỏ vào thùng rác trong cây trang chỉ hiện khi rê chuột.** Nên trên máy tính bảng, điện thoại và với người dùng bàn phím thì hai nút này không bao giờ bấm được. Đã sửa: hiện ở trang đang chọn và khi dùng phím Tab tới.

**Kiểm chứng sau khi sửa:** bộ xác minh bốn tầng của dự án chín hạng mục đều đạt, trong đó 292 bài kiểm phía máy chủ không bài nào hỏng; phía giao diện 39 bài kiểm đều đạt, có thêm bài kiểm riêng cho từng lỗi vừa sửa để lỗi không quay lại.

**Còn một thiếu sót phát hiện được nhưng chưa làm:** trang được chia sẻ riêng cho một người mà người đó không có quyền ở trang cha thì không hiện ở đâu trong thanh bên của họ, chỉ tìm được qua ô tìm kiếm. Notion giải quyết bằng mục Được chia sẻ với tôi; nên làm cùng phần chia sẻ.

## 13/12/2026

**Việc làm hôm nay: làm lại giao diện, thêm khung chat AI hỏi đáp trên tài liệu, và làm lại bộ mẫu trang.** Giao diện lấy đúng bộ màu và font của Orca (đọc thẳng từ bản dựng của Orca chứ không phỏng đoán), bố cục theo Notion: thanh bên có chọn không gian, ô tìm kiếm, Trang chủ, Trang mới, Thư viện mẫu, Hỏi VietNotion và cây trang; trang chính thành dạng ghi chú ở giữa với tiêu đề sửa được ngay trên trang; các nút xuất tệp, nhập tệp, lịch sử, đánh dấu làm mẫu gom vào menu ba chấm; thêm Trang chủ có lời chào, lối tắt và thư viện mọi trang. Tạo trang mới giờ tạo ngay một trang không tên rồi mở ra, thay cho hộp hỏi tên của trình duyệt.

**Khung chat AI hỏi đáp trên tài liệu, có xin quyền trước khi đọc rộng ra.** Nút tròn góc dưới bên phải mở khung chat bên cạnh trang, như Notion AI. Mặc định chatbot chỉ đọc trang đang mở; khi trang không có câu trả lời, nó không tự đi đọc cả không gian mà hiện thẻ hỏi người dùng: cho phép một lần, cho phép suốt cuộc trò chuyện, hoặc không — giống cách Claude hỏi trước khi đọc ra ngoài thư mục đang làm. Có ba nấc: trang đang mở, cả không gian, mọi không gian của người dùng. Câu trả lời có số dẫn nguồn, bấm vào thì mở đúng trang kể cả khi trang nằm ở không gian khác. Có nút xem nguyên văn phần đã gửi tới mô hình.

**Hai bảo đảm của khung chat, đều có bài kiểm trên PostgreSQL thật:** thứ nhất, phạm vi rộng tới đâu thì cũng chỉ đọc những trang người hỏi có quyền xem — kiểm bằng một trang lương bị giới hạn, nội dung trang đó không xuất hiện trong câu trả lời và cũng không có trong phần gửi tới mô hình; thứ hai, câu hỏi và tài liệu đều qua lớp che định danh trước khi tới mô hình — kiểm bằng câu hỏi chứa số căn cước và số điện thoại, phần gửi đi chỉ còn chỗ giữ.

**Thư viện mẫu làm lại thành 11 mẫu dạng thẻ có ảnh bìa màu**, theo các mẫu Notion được gửi: Biên bản họp, Kế hoạch ngày, Kế hoạch tuần, Theo dõi thói quen, Kế hoạch dự án, Onboarding nhân viên mới, Báo cáo tuần, Hệ thống thiết kế, Thư viện tài nguyên UX/UI (có bốn trang con và khối gấp mở chào mừng), Ghi chép môn học, Đồ án nhóm. Bố cục dựa vào khối nhấn mạnh có màu nền, bảng và khối gấp mở; chưa có chia cột và ảnh bìa thật vì trình soạn thảo chưa hỗ trợ.

**Phần kết nối ứng dụng khác (Mail, Lịch, Drive, Slack) mới là dòng ghi Sắp có trong khung chat, chưa nối thật.** Theo thứ tự đã chốt: hỏi đáp trong VietNotion làm trước.

**Lỗi tự phát hiện và sửa trong lúc làm:** so khớp từng âm tiết rời làm câu hỏi về "Lộ trình" khớp nhầm trang "Quy trình", đã đổi sang so cặp âm tiết liền nhau như ô tìm kiếm; sau khi chuyển không gian, các tin nhắn cũ trong khung chat tự đổi chữ theo không gian mới, đã sửa để mỗi tin giữ đúng nội dung lúc tạo; khung chat liệt kê mọi trang đã đọc làm nguồn, đã sửa chỉ hiện nguồn thực sự được dẫn.

**Kiểm chứng:** bộ xác minh bốn tầng của dự án chín hạng mục đều đạt, cargo test 300 bài không bài nào hỏng; giao diện 46 bài kiểm đều đạt, riêng luồng xin quyền của khung chat có bảy bài, và đã thử cài lại lỗi cũ để chắc bài kiểm bắt được.

**Giới hạn cần nói rõ khi demo:** mô hình ngôn ngữ trong bản demo là mô hình giả chạy tất định — nó chọn các dòng tài liệu khớp với câu hỏi chứ không viết câu trả lời thật, nên câu trả lời trông như trích đoạn. Đường nối tới mô hình thật đã có sẵn chỗ cắm nhưng chưa cắm; điều cần trình diễn là luồng quyền và lớp che định danh, không phải chất lượng câu trả lời.

**Lập kế hoạch kỹ thuật và phân rã công việc cho VietNotion, ghi ở docs/vietnotion_wbs.md.** Dựa trên mã nguồn thật, đặc tả OpenSpec và bảng tiến độ mục 8: chia chín module theo miền nghiệp vụ, vẽ đồ thị phụ thuộc, phân rã 24 việc MVP còn lại thành việc nửa ngày tới ba ngày, kèm epic Beta và GA, ma trận truy vết cho cả 31 dòng FR, và các kịch bản chia việc nếu đội có 1, 2, 3, 5 hoặc 8 người.

**Phát hiện quan trọng nhất khi lập kế hoạch, và là một cải chính:** phần cùng sửa thời gian thực ở máy chủ không phải đã xong chỉ thiếu giao diện như tôi báo hôm 12/12. Nội dung trang đang được ghi bằng ba đường tách rời; tài liệu cùng sửa lưu trang thành một chuỗi chữ phẳng, mất kiểu khối và thuộc tính như nét viết tay hay ô đánh dấu, và không ghi ngược về bảng nội dung chính — nên sau lần cùng sửa đầu tiên, tìm kiếm, hỏi đáp và xuất tệp sẽ thấy nội dung khác với người đang sửa. Phải thống nhất mô hình đồng bộ trước khi làm giao diện cùng sửa và offline.

**Cần mentor quyết:** phần MVP còn lại ước 32,5 công, trong khi từ 14/12 tới 31/12 có 14 ngày làm việc. Dời cùng sửa có con trỏ và offline ghi được sang Beta thì còn 23,5 công; chỉ làm việc ưu tiên cao nhất thì còn 17 công, vừa khít nếu làm cả cuối tuần. Không cắt phạm vi thì MVP không xong trước 31/12.

**Đề nghị sửa bảng tiến độ cho khớp giao diện thật:** Mẫu và Lịch sử phiên bản nâng lên 100%; Import/Export hạ về khoảng 85% vì chưa có xuất toàn bộ không gian; Cơ sở dữ liệu và Offline ghi rõ mới có máy chủ.

**Cũng trong ngày:** đã áp dụng bộ mẫu mới vào bản demo và bỏ 11 dòng tiêu đề trùng tên trang, xoá qua API để lịch sử phiên bản ghi nhận; trang người dùng tự tạo giữ nguyên.

## 14/12/2026

**Tiến độ: 17 trên 24 việc MVP trong bảng phân rã đã bấm dùng được trên giao diện, khoảng 55% khối lượng; còn khoảng 14,5 công.** Phần còn lại là lõi đồng bộ cho cùng sửa thời gian thực (bốn việc, 6,5 công), offline ghi được (3 công), đợt kiểm thử tổng và đóng gói phát hành (5 công). Mọi việc dưới đây đã thử bằng tay trên trình duyệt thật, gõ thật và tải lại trang để chắc dữ liệu đã lưu xuống máy chủ.

**Bảng dữ liệu (Database) đã có giao diện.** Từ menu ba chấm của một trang tạo được bảng dữ liệu con; thêm cột năm kiểu (chữ, số, ngày, có/không, lựa chọn), sửa ô ngay trong bảng, đổi tên, đổi kiểu, ẩn và xoá cột; lọc, sắp xếp đúng thứ tự chữ tiếng Việt, nhóm theo cột; dạng Kanban kéo thẻ giữa các cột và vị trí được lưu. Ô tìm kiếm và chatbot AI giờ tìm được cả nội dung trong các hàng của bảng, vẫn lọc theo quyền.

**Nhận xét, nhắc tên và chuông thông báo đã có giao diện.** Đặt con trỏ vào một đoạn rồi bấm nút 💬 để nhận xét về đúng đoạn đó; đoạn có nhận xét được tô nền vàng, bấm vào trích đoạn trong khung nhận xét thì cuộn tới đoạn đó. Gõ @ để nhắc tên, danh sách gợi ý chỉ gồm người có quyền xem trang, gõ không dấu cũng ra. Người được nhắc thấy số đỏ ở mục Thông báo, bấm vào thì mở đúng trang và đúng nhận xét. Có giải quyết và mở lại; người chỉ có quyền xem đọc được nhận xét nhưng không có ô viết.

**Chia sẻ: thêm mục Được chia sẻ với tôi, màn Thành viên không gian, và thanh bên theo quyền.** Như Notion, trang người khác chia sẻ cho mình nằm ở mục riêng, kể cả trang con được chia sẻ riêng mà trước đây không hiện ở đâu trong thanh bên. Quản trị thêm người vào không gian bằng đúng tên người đó gõ lúc đăng nhập. Trang chỉ được xem thì thanh bên không còn hiện nút thêm trang con và thùng rác, thay bằng dấu con mắt.

**Nhúng nội dung ngoài.** Gõ /nhúng rồi dán địa chỉ YouTube, Figma, Google Docs hay một trang web. Mở trang không tải gì từ bên ngoài; chỉ khi người dùng bấm Tải nội dung nhúng thì khung mới tải, trong chế độ hạn chế quyền. Máy chủ tự quyết nguồn nào được nhúng khung, không tin giá trị trình duyệt gửi lên. **Giới hạn phát hiện khi chụp slide: video YouTube chưa phát được** — khung chạy chế độ hạn chế quyền (không cho trang nhúng dùng bộ nhớ của chính nó) nên trình phát hiện màn đen; thử nới ra thì YouTube báo lỗi 153 vì app không gửi tên trang gốc. Muốn phát được phải nới hai thiết lập bảo mật đã ghi trong đặc tả, nên chưa tự đổi.

**Chú thích cho khung viết tay.** Theo hướng đã bàn hôm 12/12 — viết tay thì nhờ người viết tóm tắt — dưới khung viết tay có ô chú thích; chú thích này là phần chữ mà tìm kiếm, chatbot và bản xuất đọc được, thay cho câu cố định Ghi chép viết tay (N nét).

**Xuất toàn bộ không gian.** Nút Xuất toàn bộ ở Trang chủ tải về một tệp .zip: mỗi trang một tệp Markdown xếp theo cây thư mục, kèm tệp đính kèm và trang mục lục. Chỉ có phần người xuất được xem: trang ngoài quyền không có trong tệp, kể cả tên trang, và tệp báo rõ bao nhiêu trang bị loại.

**Hiện ai đang xem trang.** Có người khác đang mở cùng trang thì ảnh đại diện của họ hiện trên thanh trên, rời trang thì mất.

**Lỗi tự phát hiện và sửa trong ngày, mỗi lỗi có bài kiểm để không quay lại:**
- Lưu trang trước đây ghép khối theo vị trí, nên chèn một dòng lên đầu trang làm mọi khối phía dưới đổi mã; nhận xét và lịch sử phiên bản bám theo mã khối sẽ trôi sang đoạn khác. Đã đổi sang lưu theo danh tính khối; thử trên trình duyệt: chèn dòng lên đầu và giữa trang, các khối cũ giữ nguyên mã, nhận xét vẫn ở đúng đoạn.
- Xuất một trang sắp khối theo thứ tự tạo chứ không theo vị trí, và còn xuất cả trang con đang nằm trong thùng rác.
- Thả một trang lên trang chỉ được xem làm trang bị đưa ra ngoài cùng cây.
- Gợi ý nhắc tên hiện sai người khi gõ nhanh, vì kết quả cũ về sau kết quả mới.
- Trong bảng dữ liệu: chuyển nhanh giữa hai dạng xem thì nạp nhầm hàng của dạng xem trước; không bỏ được bộ lọc và nhóm đã đặt; cột Kanban biến mất khi kéo hết thẻ ra.
- Phát hiện khi chụp màn hình làm slide: tên hàng trong bảng dữ liệu bị cắt còn vài chữ; Trang chủ của người chỉ được chia sẻ ghi 0 trang; danh sách thành viên dính chữ; lúc mất kết nối, chủ trang lại thấy câu Bạn chỉ có quyền xem.

**Chatbot hỏi đáp:** thêm bốn bài kiểm trên PostgreSQL thật — câu hỏi có đáp án, hai người quyền khác nhau hỏi cùng câu, câu trả lời gom từ ba trang, tài liệu có tên và số điện thoại nhân sự bị che khi gửi đi mà vẫn hiện đúng trong câu trả lời. Còn thiếu: trích dẫn mới trỏ tới trang, chưa cuộn tới đúng đoạn.

**Kiểm chứng:** bộ xác minh của dự án chín hạng mục đều đạt; phía máy chủ 318 bài kiểm, phía giao diện 82 bài kiểm, không bài nào hỏng; các bài kiểm mới đều đã thử cài lại lỗi cũ để chắc bài kiểm bắt được.

**Đọc khi mất kết nối.** Trang đã mở được lưu trên máy; đã thử bằng cách tắt máy chủ: trang vẫn đọc được, có băng vàng Mất kết nối tới máy chủ, không gõ được; bật lại máy chủ thì băng tự tắt. Thoát tài khoản thì xoá sạch bản lưu. Còn thiếu: ghi được khi offline. Cùng sửa thời gian thực có con trỏ vẫn chờ lõi đồng bộ.

**Cần mentor quyết:** một, giữ cùng sửa thời gian thực trong MVP thì cần thêm 6,5 công cho lõi đồng bộ, còn dời sang Beta thì phần MVP còn lại khoảng 8 công, xong trước 31/12 (nhắc lại từ 13/12); hai, nhúng YouTube nới chế độ hạn chế quyền để phát được video, hay giữ chặt và chỉ hiện liên kết.

**Lưu ý cho bản demo:** bản demo đang chạy mã cũ; muốn trình diễn các phần trên phải chạy thêm một bước nâng cấp cơ sở dữ liệu (chỉ thêm cột, không xoá dữ liệu) rồi khởi động lại.

**Slide báo cáo ngày 14/12:** 15 trang, mỗi tính năng một trang có ảnh chụp thật từ bản thử nghiệm, lời nói kèm ở phần ghi chú người trình bày: https://claude.ai/artifact/CZQkiwSRazVoeDoMhyMnxV

**Lưu ý về bản thử:** trong lúc chạy thử tự động, hai trang bị kéo thả nhầm sang trang khác vì cú bấm của máy thử bị hiểu thành thao tác kéo; đã đưa về chỗ cũ. Người dùng thật cũng có thể kéo nhầm như vậy mà không có nút hoàn tác — nên thêm thông báo kèm Hoàn tác sau mỗi lần chuyển trang.

**Bổ sung cuối ngày — thao tác với hàng và cột trong bảng dữ liệu (anh báo còn thiếu).** Mỗi hàng có tay nắm ⋮⋮ ở đầu dòng: bấm ra menu Thêm hàng phía trên, Thêm hàng phía dưới, Chuyển lên, Chuyển xuống, Xoá hàng; hoặc kéo tay nắm thả lên nửa trên/nửa dưới hàng khác để đổi chỗ. Xoá hàng là bỏ vào Thùng rác, có nút Hoàn tác ngay dưới bảng, khôi phục về đúng chỗ cũ. Menu của cột thêm: Thêm cột bên trái, Thêm cột bên phải, Chuyển sang trái, Chuyển sang phải. Khi bảng đang sắp xếp theo một cột thì không cho dời hàng bằng tay (thứ tự do cột quyết) và ghi rõ lý do. Máy chủ thêm vị trí cho từng hàng (một bước nâng cấp cơ sở dữ liệu chỉ thêm cột, hàng cũ giữ nguyên thứ tự). Đã thử trên trình duyệt thật cả năm thao tác hàng, kéo thả và hai thao tác cột, tải lại trang vẫn giữ. Bài kiểm: 5 bài mới trên PostgreSQL thật (kể cả chèn 80 lần liên tiếp vào cùng một chỗ và lật trang theo thứ tự tự đặt), 6 bài giao diện; bộ xác minh 9/9, máy chủ 323 bài, giao diện 88 bài.

**Bổ sung — Hỏi VietNotion chỉ hiện những gì truy xuất được.** Theo góp ý câu trả lời của mô hình giả trông còn thô: khung chat không hiện câu trả lời viết ra nữa mà hiện thẳng kết quả truy xuất — "Tìm thấy N đoạn trong M trang", mỗi trang một thẻ (tên trang, tên không gian khi đọc mọi không gian), dưới là tối đa ba đoạn khớp nhất, chữ khớp câu hỏi được tô đậm (gõ không dấu vẫn tô đúng chữ có dấu, hư từ như "trong", "bao nhiêu" không tô). Bấm một đoạn thì mở trang, cuộn tới đúng đoạn đó và nháy nền vàng. Luồng xin quyền đọc rộng ra giữ nguyên. Khi thử thật phát hiện gõ không dấu làm "ly", "nghi" trùng nhầm "lý do", "đề nghị" nên một trang không liên quan bị coi là đã tìm thấy và không xin đọc rộng ra; đã siết: đoạn cộng tên trang phải phủ ít nhất nửa số từ có nghĩa của câu hỏi, có bài kiểm cho đúng tình huống này. Bộ xác minh 9/9, máy chủ 325 bài, giao diện 89 bài. Còn một điểm nên cải thiện: thứ tự trang lấy nguyên từ tầng tìm kiếm, nên có lúc trang có một dòng bảng khớp đứng trên trang đúng chủ đề.

## 15/12/2026

**Tiến độ: dòng VietNotion trên bảng tiến độ đạt khoảng 97% (≈50,5/52 công), tính theo phần bấm dùng được trên giao diện.** Các mục 8.1 đến 8.15 đã dùng được (100%); còn Kiểm thử & sửa lỗi khoảng 50% (bộ kiểm tra tự động đều đạt, chưa có đợt thử với người dùng thật) và Đóng gói & phát hành khoảng 75% (web và app máy tính đã phát hành, còn ký số app và bản phát hành cuối). Báo cáo này gồm cả phần làm từ chiều tối 14/12.

**Bản dùng thử đã lên mạng, chạy 24/7 không cần máy cá nhân bật:** https://vietnotion-qaci.pages.dev — đăng nhập bằng Google hoặc email (Firebase), máy chủ trên Azure, cơ sở dữ liệu Neon. App cho Mac (chip Apple và Intel) và Windows tải ở https://github.com/Qaci-Vietsoft/VietNotion/releases/tag/desktop-v0.5.1; app mở đúng bản web nên luôn có tính năng mới nhất mà không cần cài lại. App chưa ký số nên Windows báo "Unknown publisher", Mac cần chuột phải chọn Open ở lần đầu.

**Copilot đã dùng mô hình AI thật: Gemma 3 4B chạy trên máy chủ của mình (Azure, 4 lõi CPU).** Viết tiếp, tóm tắt, dịch trong trang và Hỏi VietNotion đều trả lời bằng mô hình thật; câu trả lời hỏi đáp kèm số nguồn [1], [2] bấm vào mở đúng trang. Văn bản vẫn được che tên, số điện thoại, CCCD… trước khi tới mô hình, và mô hình giữ nguyên các mã che khi trả lời. Đo trên Azure: sinh khoảng 13 token/giây, một lần tóm tắt 15–35 giây, hỏi đáp 30–50 giây. Câu hỏi không có trong tài liệu thì báo không tìm thấy ngay, không gọi mô hình nên không bịa. Máy mô hình tự tắt khi không dùng; lần đầu sau khi tắt cần 1–2 phút khởi động, nên trước buổi demo mở khung AI sớm vài phút. Chi phí khoảng 0,45 USD mỗi giờ máy mô hình đang bật, trừ vào gói Azure for Students.

**Thêm người phải qua lời mời và được chấp nhận; chia sẻ ghi chú theo bốn mức quyền.** Quản trị mời bằng email ở mục Thành viên (người chưa đăng nhập lần nào cũng mời được); người nhận thấy khung Lời mời dành cho bạn, bấm Chấp nhận mới vào. Người được mời vào là thành viên chứ không phải quản trị, sửa tình trạng hai bên đều là trưởng nhóm. Nút Chia sẻ trên trang mời được cả người ngoài không gian bằng email, chọn Chỉ xem, Bình luận, Chỉnh sửa hoặc Toàn quyền; người ngoài chỉ thấy đúng trang đó và trang con.

**Thư viện mẫu: 45 mẫu tiếng Việt chia 9 nhóm, và nhập mẫu Notion bằng link.** Chọn mẫu trên thư viện của Notion, dán link vào Thư viện mẫu, mẫu được kéo về thành nhóm "Từ Notion", gồm trang con, bảng dữ liệu (giữ thứ tự cột) và nội dung bên trong các hàng. Đã thử với ba mẫu Notion thật, mỗi lần 1–3 giây. Mẫu trả phí hoặc trang chưa bật chia sẻ công khai thì không nhập được và báo rõ lý do. Cùng lúc sửa một lỗi cũ: tạo trang từ mẫu trước đây làm mất cấu trúc bảng dữ liệu, nay chép đủ cột, dạng xem, hàng và ô.

**Bảng dữ liệu có tự động hoá:** đặt luật kiểu "khi Trạng thái đổi sang Xong thì báo cho người phụ trách" hoặc "hàng mới tự điền giá trị"; người được báo nhận thông báo ở chuông.

**Tìm kiếm nhảy tới đúng đoạn:** bấm một kết quả tìm kiếm thì mở trang, cuộn tới đoạn liên quan nhất và nháy nền vàng để dễ thấy.

**Gõ @ trong ghi chú:** hiện danh sách người trong không gian để nhắc tên (người đó nhận thông báo) và danh sách trang để chèn liên kết.

**Kéo to nhỏ khung và khung vẽ không giới hạn:** ảnh, nhúng, sơ đồ, viết tay kéo góc để đổi kích thước. Khung viết tay mở được thành trang vẽ riêng không giới hạn diện tích, có công cụ vẽ hình, mũi tên, chữ như Excalidraw, và nút Về tâm đưa về vùng có nhiều nội dung nhất.

**Giao diện làm lại theo bộ quy tắc thiết kế (ui-ux-pro-max, baseline-ui):** biểu tượng thống nhất thay cho emoji (emoji hiện khác nhau trên Windows và Mac), font Be Vietnam Pro thiết kế cho tiếng Việt, vòng sáng khi dùng bàn phím, vùng bấm 44 điểm trên màn cảm ứng, chữ trên nền màu đủ tương phản ở chế độ tối. **Trên điện thoại trước đây không mở được thanh bên nên không chuyển được trang** — nay có nút ☰ mở thanh bên dạng ngăn kéo.

**Các đợt 1–4 cũng đã lên bản mạng:** ghi được khi mất mạng và tự đồng bộ lại; bảng dữ liệu thêm dạng lịch, thư viện, dòng thời gian, quan hệ giữa bảng, cột tổng hợp và công thức; nhật ký kiểm toán; sao lưu và phục hồi không gian; quy trình phê duyệt tài liệu; xuất bản trang ra web có kiểm thông tin cá nhân trước; API, webhook và cổng MCP cho công cụ ngoài; tiện ích lưu trang web.

**Kiểm chứng:** máy chủ 445 bài kiểm, giao diện 162 bài kiểm, bộ xác minh 9/9 hạng mục, đều đạt. Các phần mới đều đã bấm thử trên trình duyệt (bản chạy ở máy) với nhiều tài khoản. Mã đã gộp vào nhánh main (PR #10).

**Chưa tự kiểm được, cần người có tài khoản thử giúp:** Copilot trên bản mạng (cần đăng nhập Firebase); đăng nhập Google trong app Windows sau khi đã thêm địa chỉ chuyển hướng ở Google Cloud.

**Cần mentor biết hoặc quyết:** một, cùng sửa thời gian thực có con trỏ người khác đã dời sang Beta (hiện chỉ có hiển thị ai đang xem trang); hai, Copilot dùng Gemma 3 4B tự chạy trên CPU nên chậm hơn dịch vụ AI trả phí, đủ để demo — nếu cần nhanh hơn thì phải có GPU hoặc API trả phí; ba, nhập mẫu Notion dựa vào giao diện nội bộ của Notion, không phải API chính thức, Notion đổi thì tính năng có thể ngừng chạy; bốn, ký số app Mac/Windows cần mua chứng chỉ nếu phát hành rộng.

## 16/12/2026

**Tiến độ: dòng VietNotion trên bảng tiến độ trên 97%, tính theo phần bấm dùng được trên giao diện.** Các mục 8.1 đến 8.15 vẫn dùng được (100%). Kiểm thử & sửa lỗi tăng từ khoảng 50% lên khoảng 70%: đã kiểm xong các chức năng khi đi cùng nhau, còn thiếu đợt thử với người dùng thật. Đóng gói & phát hành giữ khoảng 75%: VietNotion 1.0 đã có gói cho cửa hàng V-Eco (f-app.toml, giấy phép MIT, chính sách riêng tư, app máy tính 1.0.0), nhưng phần làm hôm nay chưa đưa lên bản mạng.

**Trọng tâm hôm nay: làm cho các chức năng chạy đúng khi đi cùng nhau.** Từng chức năng riêng lẻ đã ổn, nhưng khi một thao tác đổi trạng thái (mời ra khỏi không gian, đổi quyền, chuyển trang, bỏ thùng rác, sao chép, hai người cùng sửa) thì các chức năng khác chưa theo kịp. Đã lập kế hoạch kiểm tra theo bảng: 6 nhóm thao tác × 11 chỗ đọc dữ liệu (cây trang, tìm kiếm, Copilot, liên kết, thông báo, bảng dữ liệu, duyệt tài liệu, xuất bản, xuất tệp, API, danh sách thành viên), làm theo 4 đợt, ghi kết quả từng ô ở docs/plan_kiem_tra_ket_hop.md. Mỗi nhóm thành một bài kiểm kịch bản chạy trên cơ sở dữ liệu thật và giữ lại, để lỗi không quay lại.

**Tìm và sửa 20 lỗi kết hợp (ghi từng lỗi trong bảng kết quả), nặng nhất là năm lỗi sau.** Một, hai người cùng mở một trang thì mất chữ: lần tự lưu thứ hai của người này xoá đoạn người kia vừa thêm và đổi ngược chữ người kia vừa sửa; nay mỗi người chỉ gửi đúng thay đổi của mình, và màn hình tự cập nhật chữ người kia sau khoảng 1 giây (đã thử bằng hai tài khoản trên trình duyệt). Hai, trang đã bỏ thùng rác vẫn tìm thấy, Copilot vẫn đọc, vẫn mở thẳng và xuất tệp được kể cả qua API; nay biến mất ở mọi chỗ, khôi phục thì quay lại đủ. Ba, sao chép một trang riêng tư thì bản sao mở cho cả không gian, khôi phục sao lưu cũng vậy; nay bản sao không bao giờ rộng quyền hơn bản gốc. Bốn, bấm Khôi phục trong lịch sử phiên bản mà trang không đổi gì và mất kiểu khối; nay khôi phục đúng nguyên trang. Năm, vừa sửa xong phải chờ tới 60 giây mới tìm thấy chữ mới; nay tìm thấy ngay.

**Vào không gian là thấy nội dung của không gian.** Trước đây trang nào tạo ra cũng chỉ người tạo xem được, nên người được mời vào gần như không thấy gì (thử: vào "Công ty VietSoft" chỉ thấy 1/35 trang). Nay làm như Notion: thanh bên chia ba mục Không gian chung (mọi thành viên thấy và sửa được), Riêng tư (chỉ mình) và Được chia sẻ với tôi; trang mới mặc định nằm ở Không gian chung, muốn giữ riêng thì bấm + ở mục Riêng tư.

**Chia sẻ làm lại theo kiểu Notion.** Một ô mời duy nhất: gõ tên thì gợi ý thành viên (gõ không dấu cũng ra), gõ email thì mời người ngoài. Đổi hoặc gỡ quyền ngay tại từng dòng. Thêm mục Quyền chung: chỉ người được mời, hoặc mọi người trong không gian với một mức quyền. Nút Sao chép liên kết mở thẳng đúng trang. Người ngoài được mời xem một trang là khách: chỉ thấy đúng trang đó, không bao giờ thấy trang chung, không xem được danh sách email của cả công ty.

**Soạn ghi chú: lệnh "/" tìm được bằng cả tiếng Việt và tiếng Anh.** Nhãn vẫn hiện tiếng Việt, nhưng gõ tên như Notion (/heading 1, /to-do list, /divider, /equation) hay tiếng Việt có dấu, không dấu (/bảng, /trich dan), gõ sót chữ (/bulet) đều ra đúng lệnh, mục khớp nhất đứng đầu để bấm Enter là chọn đúng. Đã đo gõ chữ trên trang 300 đoạn: không phím nào phản hồi chậm quá một khung hình (16 ms).

**Copilot không đọc to số CCCD, số điện thoại.** Ngoài lớp che định danh trước khi gửi cho mô hình (đã có), câu trả lời và đoạn trích nay chỉ hiện số đã che một phần (•••••••678), tên người vẫn hiện, kèm dòng báo đã ẩn gì. Dưới mỗi câu trả lời có nút xem đúng văn bản đã gửi cho mô hình, để chứng minh khi demo là định danh đã được che. Copilot trên bản mạng hiện dùng Gemini (dịch vụ ngoài), văn bản vẫn chỉ đi ra sau khi che.

**Ảnh cho cửa hàng:** đã chụp 5 ảnh 2880×1800 (trang chủ và menu, soạn thảo với lệnh "/", bảng dữ liệu Kanban, Copilot trả lời có nguồn, thư viện mẫu) ở docs/anh-store/.

**Kiểm chứng:** máy chủ 477 bài kiểm (tăng 32 so với hôm qua, phần lớn là kịch bản kết hợp), giao diện 234 bài kiểm, đều đạt. Các phần chính đã bấm thử trên trình duyệt bằng bản chạy ở máy, có thử hai tài khoản cùng lúc.

**Chưa làm, cần lưu ý:** phần làm hôm nay mới ở máy, chưa đẩy lên GitHub và chưa đưa lên bản mạng. Khi đưa lên cần chạy thêm 4 bước nâng cấp cơ sở dữ liệu (0025–0028). Bước 0026 sẽ mở các trang hiện có trên bản mạng cho thành viên của từng không gian, theo quyết định ở trên.

**Cần mentor biết hoặc quyết:** một, cùng sửa từng phím như Google Docs chưa làm: hiện thấy chữ người kia sau mỗi lần họ lưu (khoảng 1 giây) và không còn mất chữ, còn thấy từng phím cần nối trình soạn thảo vào kênh thời gian thực, là việc lớn; hai, trang mới mặc định mở cho cả không gian, giống Notion, ai cần giữ riêng thì chọn mục Riêng tư; ba, trang đã xuất bản ra web vẫn công khai khi đổi quyền trong không gian (giống Notion), muốn gỡ thì tắt xuất bản; bốn, việc tiếp theo dự kiến là làm lại giao diện theo bộ thiết kế VietSoft (nền xám nhạt, thẻ trắng, màu chàm, font Be Vietnam Pro).

## 17/12/2026

**Tiến độ: dòng VietNotion trên bảng tiến độ vẫn trên 97%, tính theo phần bấm dùng được trên giao diện; Đóng gói & phát hành tăng từ khoảng 75% lên khoảng 85%.** Các mục 8.1 đến 8.15 vẫn dùng được (100%). Từ báo cáo trước đã phát hành ba bản 1.2, 1.3, 1.4: mỗi bản có bản cài cho macOS (chip Apple và Intel) và Windows trên trang Releases, đều đã đưa lên bản mạng (giao diện, máy chủ, cơ sở dữ liệu). Gói VietNotion cho cửa hàng V-Eco đã nâng lên 1.3 và đang chờ anh Thành duyệt. Kiểm thử & sửa lỗi giữ khoảng 70%: vẫn thiếu đợt thử với người dùng thật.

**Bản 1.2: giao diện theo bộ thiết kế VietSoft.** Nền xám nhạt, thẻ trắng, màu chàm, font Be Vietnam Pro, bo góc theo VietSoft; có nút chọn giao diện Sáng, Tối hoặc Theo máy; thanh bên, trang ghi chú, trang chủ và thư viện mẫu thống nhất với các app VietSoft khác.

**Bản 1.3: viết tay gộp vào bảng vẽ toàn màn hình.** Gõ /viet tay hay /ve đều chèn một bảng vẽ, bấm vào mở toàn màn hình kiểu Excalidraw: viết bằng bút, vẽ hình, mũi tên, gõ chữ, chèn ảnh. Có chế độ bút: chỉ bút cảm ứng mới vẽ, ngón tay dùng để cuộn, tránh lòng bàn tay chạm nhầm thành nét. Bảng vẽ theo giao diện sáng/tối của app. Khung viết tay cũ vẫn mở được và có nút chuyển sang bảng vẽ, giữ nguyên nét, màu và chú thích. Ảnh trong bảng vẽ lưu ở kho tệp của trang, bảng vẽ chỉ giữ đường dẫn tới tệp đó; máy chủ bỏ mọi ảnh trỏ ra ngoài.

**Bản 1.3: trang giới thiệu và trang đăng nhập riêng.** Người chưa đăng nhập thấy trang giới thiệu theo kiểu trang sản phẩm OneNote: phần mở đầu, sáu dải tính năng có ảnh chụp thật của app (Hỏi VietNotion có dẫn nguồn, bảng vẽ, chia sẻ và duyệt, cơ sở dữ liệu, mẫu tiếng Việt, tìm không dấu), dải ứng dụng, điểm mạnh và chân trang; hiệu ứng nhẹ, có nút tạm dừng. Trang chỉ nói những gì app đã làm được và chưa có bảng giá, chỉ ghi "Miễn phí trong giai đoạn thử nghiệm". Đăng nhập chuyển sang một trang riêng: thẻ đăng nhập ở giữa trên nền app làm mờ; mở liên kết tới một trang khi chưa đăng nhập thì vào thẳng trang đăng nhập, đăng nhập xong mở đúng trang đó.

**Bản 1.4: hiển thị công thức toán và giao việc trong bảng dữ liệu.** Khối công thức nay hiện công thức đã dựng (KaTeX), bấm vào để sửa, gõ sai thì báo lỗi ngay tại khối, xuất HTML và PDF có công thức. Bảng dữ liệu có thêm cột Người phụ trách (chọn một hay nhiều thành viên), nút lọc "Của tôi" ở mọi kiểu xem, kanban nhóm theo người, người được giao nhận thông báo ở chuông. Bản này cũng nâng các thư viện có lỗ hổng bảo mật ở máy chủ và giao diện (bộ quét V-Eco và npm audit), giao diện còn 0 lỗ hổng.

**Chia phần việc còn lại thành 19 việc, 4 đợt, ghi trong thư mục tickets của repo.** Mỗi việc ghi mục tiêu, khi nào coi là xong, tệp liên quan, ước lượng, và ai làm: phần code giao cho agent AI, phần cần người (thiết kế, thử trên thiết bị thật, quyết định nghiệp vụ) giao cho nhóm. Đợt 1 phần của agent đã xong và nằm trong bản 1.4 (6 việc, các agent làm song song rồi gộp lần lượt, mỗi việc kiểm trên CI trước khi gộp). Còn lại: đợt 2 làm việc nhóm (cùng sửa thấy con trỏ của nhau, xuất bản có mật khẩu và hạn dùng, cài như app từ trình duyệt), đợt 3 tìm kiếm theo ý nghĩa và AI tự điền cột, đợt 4 các việc cần quyết định trước.

**Kiểm chứng:** bản 1.4 có giao diện 257 bài kiểm và toàn bộ bài kiểm máy chủ đạt trên CI; bảng vẽ, chèn ảnh rồi tải lại trang, chế độ tối, chuyển khung viết tay cũ, trang giới thiệu ở màn rộng và màn điện thoại đã bấm thử trên trình duyệt. Trước khi nâng cơ sở dữ liệu trên mạng đã sao lưu, bước nâng cho cột Người phụ trách chỉ thêm, bản máy chủ cũ vẫn chạy được nếu phải lùi. Bản mạng sau khi nâng: máy chủ báo khoẻ, kết nối cơ sở dữ liệu bình thường.

**Chưa làm, cần lưu ý:** một, bản 1.4 nâng thư viện kiểm tra đăng nhập; mã đăng nhập giả bị từ chối đúng cách nhưng chưa ai đăng nhập bằng tài khoản Google hoặc email thật trên bản mạng, cần thử ngay, không vào được thì lùi máy chủ về 1.3; hai, chế độ bút mới thử bằng giả lập, chưa thử trên iPad thật; ba, giao diện bảng vẽ còn tiếng Anh vì bản dịch tiếng Việt của thư viện Excalidraw mới được 49%, thư viện chỉ bật từ 85%; bốn, gói V-Eco ở repo anh Thành vẫn ghim bản 1.3, có thể nâng lên 1.4.

**Cần mentor biết hoặc quyết:** một, quản lý dự án và công việc làm ngay trong VietNotion (mở rộng từ cột Người phụ trách) hay để app khác trong bộ lo; hai, có làm ghi âm và chuyển giọng nói thành chữ không, nếu làm thì chạy mô hình tại chỗ hay gọi dịch vụ ngoài; ba, đăng nhập doanh nghiệp qua V-Eco cần thông tin đăng nhập một lần của V-Eco từ anh Thành; bốn, tìm kiếm theo ý nghĩa cần chọn mô hình nhúng tiếng Việt và nơi chạy (thêm chi phí Azure hay dùng dịch vụ ngoài).
