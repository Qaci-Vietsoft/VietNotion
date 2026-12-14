"""Các mẫu bổ sung cho thư viện mẫu của VietNotion, viết lại bằng tiếng Việt theo nhu cầu phổ biến của
từng nhóm (công việc, dự án, kỹ thuật, marketing, nhân sự, học tập, cuộc sống, làm tự do).

Đây là mẫu **gốc**, không chép nội dung của mẫu nào đang bán hay đăng công khai ở nơi khác; chỉ lấy ý
tưởng chung về loại tài liệu mà người ta thường cần (OKR, RACI, PRD, hoá đơn…). Dùng các hàm dựng khối
của `templates.py`.
"""

LINE = "Ngày lập: {{ngay}} — Người lập: {{nguoi_tao}}"


def build(h, p, bullet, num, todo, callout, quote, divider, toggle, table, flat, math, diagram):
    T = []

    def add(category, title, *blocks):
        T.append({"category": category, "title": title, "blocks": flat(*blocks)})

    # ---------------------------------------------------------------- Công việc
    add("Công việc", "🎯 Mục tiêu quý (OKR)",
        callout("**Quý:** …   **Chủ sở hữu:** {{nguoi_tao}}   " + "**Cập nhật:** {{ngay}}", "note"),
        p("Mục tiêu (O) trả lời “đi đâu”, kết quả then chốt (KR) trả lời “biết đã tới chưa” — phải đo được bằng con số."),
        h("Mục tiêu 1"),
        table(["Kết quả then chốt (KR)", "Hiện tại", "Mục tiêu", "Tiến độ", "Ghi chú"],
              [["KR1: …", "0", "100", "0%", ""], ["KR2: …", "0", "100", "0%", ""], ["KR3: …", "0", "100", "0%", ""]]),
        h("Mục tiêu 2"),
        table(["Kết quả then chốt (KR)", "Hiện tại", "Mục tiêu", "Tiến độ", "Ghi chú"],
              [["KR1: …", "0", "100", "0%", ""], ["KR2: …", "0", "100", "0%", ""]]),
        h("Nhìn lại cuối quý"),
        toggle("Điều đã làm được", [p("")]),
        toggle("Điều chưa làm được và vì sao", [p("")]),
        callout("Chấm 0,0–1,0: 0,7 là “đạt tốt”. Đạt trọn 1,0 thường nghĩa là mục tiêu đặt chưa đủ tham vọng.", "success"))

    add("Công việc", "📑 Quy trình chuẩn (SOP)",
        callout("**Tên quy trình:** …   **Phiên bản:** 1.0   **Chủ quy trình:** {{nguoi_tao}}   **Hiệu lực từ:** {{ngay}}", "note"),
        h("Mục đích và phạm vi"),
        p("Quy trình này dùng để … Áp dụng cho … Không áp dụng cho …"),
        h("Các bước"),
        num("Bước 1: … (ai làm, trong bao lâu)"),
        num("Bước 2: …"),
        num("Bước 3: …"),
        h("Sơ đồ"),
        diagram("graph LR\n  A[Bắt đầu] --> B{Điều kiện?}\n  B -- Có --> C[Thực hiện]\n  B -- Không --> D[Trả lại / bổ sung]\n  C --> E[Hoàn tất]", {"engine": "mermaid"}),
        h("Biểu mẫu và công cụ liên quan"),
        bullet("…"),
        callout("Gặp trường hợp ngoại lệ không có trong quy trình: hỏi chủ quy trình, rồi cập nhật tài liệu này.", "warning"))

    add("Công việc", "🤝 Họp 1-1",
        callout("**Với:** …   **Ngày:** {{ngay}}   **Chu kỳ:** hai tuần một lần", "note"),
        h("Nhìn lại từ lần trước"),
        todo("Việc đã hẹn: …"), todo("Việc đã hẹn: …"),
        h("Hôm nay muốn bàn"),
        table(["Chủ đề", "Của ai", "Ghi chú"], [["", "", ""], ["", "", ""]]),
        h("Phản hồi hai chiều"),
        toggle("Điều đang làm tốt", [p("")]),
        toggle("Điều cần cải thiện", [p("")]),
        toggle("Tôi có thể giúp gì thêm?", [p("")]),
        h("Việc sau buổi này"),
        todo(""), todo(""))

    add("Công việc", "🗂️ Sổ tay phòng ban",
        callout("Một nơi để người mới đọc là hiểu phòng làm gì, ai làm gì, xin gì ở đâu.", "note"),
        h("Phòng ban làm gì"),
        p("Sứ mệnh một câu: …"),
        h("Con người"),
        table(["Họ tên", "Vai trò", "Việc hay được hỏi", "Liên hệ"], [["", "", "", ""], ["", "", "", ""], ["", "", "", ""]]),
        h("Quy trình thường dùng"),
        bullet("Xin thiết bị: …"), bullet("Xin nghỉ phép: …"), bullet("Thanh toán chi phí: …"),
        h("Hỏi đáp nhanh"),
        toggle("Làm sao liên hệ khi cần gấp?", [p("")]),
        toggle("Họp định kỳ của phòng ở đâu, khi nào?", [p("")]))

    # ---------------------------------------------------------------- Dự án
    add("Dự án", "🗺️ Lộ trình theo quý",
        callout("Lộ trình là **hướng đi**, không phải lời hứa ngày giao. Ghi rõ điều chắc chắn và điều còn thử nghiệm.", "note"),
        table(["Quý", "Chủ đề", "Việc chính", "Trạng thái"],
              [["Q1", "…", "…", "Đang làm"], ["Q2", "…", "…", "Dự kiến"], ["Q3", "…", "…", "Dự kiến"], ["Q4", "…", "…", "Ý tưởng"]]),
        h("Ghi chú cho từng chủ đề"),
        toggle("Chủ đề Q1: vì sao làm, đo thành công thế nào", [p("")]),
        toggle("Chủ đề Q2", [p("")]),
        h("Chưa xếp vào quý nào"),
        bullet("…"))

    add("Dự án", "👥 Ma trận RACI",
        callout("**R**ealize (làm) · **A**ccountable (chịu trách nhiệm cuối — mỗi việc chỉ MỘT người) · **C**onsulted (hỏi ý kiến) · **I**nformed (được báo).", "note"),
        table(["Công việc", "Người A", "Người B", "Người C", "Người D"],
              [["Lập kế hoạch", "A", "R", "C", "I"], ["Thiết kế", "I", "A", "R", "C"], ["Triển khai", "C", "I", "A/R", "I"], ["Nghiệm thu", "A", "C", "R", "I"]]),
        callout("Kiểm tra: mỗi dòng đúng một chữ A; không ai ôm quá nhiều chữ R cùng lúc.", "warning"))

    add("Dự án", "🧱 Cấu trúc phân rã công việc (WBS)",
        p("Chia sản phẩm cuối của dự án thành các gói việc nhỏ dần cho tới khi giao được cho một người trong vài ngày."),
        toggle("1. Khởi động", [bullet("1.1 Chốt phạm vi"), bullet("1.2 Lập nhóm"), bullet("1.3 Họp khởi động")]),
        toggle("2. Thiết kế", [bullet("2.1 Yêu cầu"), bullet("2.2 Giải pháp"), bullet("2.3 Duyệt thiết kế")]),
        toggle("3. Thực hiện", [bullet("3.1 …"), bullet("3.2 …")]),
        toggle("4. Nghiệm thu và bàn giao", [bullet("4.1 Kiểm thử"), bullet("4.2 Đào tạo"), bullet("4.3 Bàn giao")]),
        h("Ước lượng"),
        table(["Gói việc", "Người làm", "Số ngày", "Phụ thuộc"], [["1.1", "", "", ""], ["2.1", "", "", "1.1"]]))

    add("Dự án", "🏃 Backlog và Sprint",
        callout("**Sprint:** …   **Từ:** …   **Đến:** …   **Mục tiêu sprint:** một câu.", "note"),
        h("Sprint hiện tại"),
        table(["Việc", "Người làm", "Điểm", "Trạng thái"],
              [["", "", "3", "Chưa làm"], ["", "", "5", "Đang làm"], ["", "", "2", "Xong"]]),
        h("Backlog đã xếp ưu tiên"),
        num("…"), num("…"), num("…"),
        h("Buổi nhìn lại (retro)"),
        toggle("Làm tốt", [p("")]), toggle("Làm chưa tốt", [p("")]), toggle("Sẽ thử ở sprint sau", [p("")]))

    add("Dự án", "🧯 Quản lý rủi ro",
        p("Rủi ro là điều **có thể** xảy ra. Điều đã xảy ra là vấn đề — chuyển sang bảng việc."),
        table(["Rủi ro", "Khả năng (1–5)", "Tác động (1–5)", "Điểm", "Cách giảm / dự phòng", "Người theo dõi"],
              [["…", "3", "4", "12", "", ""], ["…", "2", "5", "10", "", ""], ["…", "4", "2", "8", "", ""]]),
        callout("Điểm = Khả năng × Tác động. Từ 15 trở lên: bàn ngay trong buổi họp dự án gần nhất.", "danger"))

    # ---------------------------------------------------------------- Kỹ thuật & Sản phẩm
    add("Kỹ thuật & Sản phẩm", "📘 Đặc tả sản phẩm (PRD)",
        callout("**Tính năng:** …   **Chủ sản phẩm:** {{nguoi_tao}}   **Trạng thái:** Nháp   **Cập nhật:** {{ngay}}", "note"),
        h("Vấn đề"),
        p("Ai gặp vấn đề gì, bao nhiêu người, hiện họ xoay xở ra sao?"),
        h("Mục tiêu và cách đo"),
        table(["Mục tiêu", "Chỉ số", "Hiện tại", "Mục tiêu"], [["", "", "", ""]]),
        h("Không nằm trong phạm vi"),
        bullet("…"),
        h("Yêu cầu"),
        table(["#", "Người dùng cần", "Để", "Ưu tiên"], [["1", "…", "…", "Phải có"], ["2", "…", "…", "Nên có"]]),
        h("Thiết kế và luồng"),
        p("Dán liên kết thiết kế, sơ đồ luồng."),
        h("Câu hỏi còn mở"),
        todo(""), todo(""),
        h("Kế hoạch ra mắt"),
        table(["Mốc", "Ngày", "Người phụ trách"], [["Nội bộ dùng thử", "", ""], ["Ra mắt giới hạn", "", ""], ["Ra mắt rộng", "", ""]]))

    add("Kỹ thuật & Sản phẩm", "🏗️ Tài liệu thiết kế kỹ thuật",
        callout("**Hệ thống:** …   **Tác giả:** {{nguoi_tao}}   **Người duyệt:** …   **Ngày:** {{ngay}}", "note"),
        h("Bối cảnh và mục tiêu"),
        p("Vì sao cần thay đổi này, và thế nào là xong?"),
        h("Kiến trúc đề xuất"),
        diagram("graph TD\n  Client[Ứng dụng] --> API[Máy chủ API]\n  API --> DB[(Cơ sở dữ liệu)]\n  API --> Queue[[Hàng đợi]]\n  Queue --> Worker[Tiến trình nền]", {"engine": "mermaid"}),
        h("Giao diện giữa các thành phần"),
        ("code", "POST /api/ví-dụ\n{\n  \"trường\": \"giá trị\"\n}", {"language": "http"}),
        h("Các phương án đã cân nhắc"),
        table(["Phương án", "Ưu", "Nhược", "Chọn?"], [["A", "", "", "☐"], ["B", "", "", "☐"]]),
        h("Bảo mật, hiệu năng, vận hành"),
        bullet("Dữ liệu nhạy cảm đi qua đâu, ai đọc được?"), bullet("Tải dự kiến và giới hạn"), bullet("Cách theo dõi và lùi về"),
        h("Kế hoạch triển khai"),
        num("…"), num("…"))

    add("Kỹ thuật & Sản phẩm", "🐞 Báo cáo sự cố (postmortem)",
        callout("Mục đích là **học và sửa quy trình**, không tìm người để đổ lỗi.", "warning"),
        table(["Mục", "Nội dung"], [["Sự cố", "…"], ["Mức độ", "Nghiêm trọng / Cao / Trung bình"], ["Bắt đầu – kết thúc", "…"], ["Ai bị ảnh hưởng", "…"], ["Người viết", "{{nguoi_tao}} — {{ngay}}"]]),
        h("Diễn biến theo thời gian"),
        table(["Giờ", "Điều xảy ra", "Ai làm gì"], [["", "Phát hiện", ""], ["", "Xác định nguyên nhân", ""], ["", "Khắc phục", ""]]),
        h("Nguyên nhân gốc"),
        p("Hỏi “vì sao” ít nhất năm lần."),
        h("Điều làm tốt / chưa tốt"),
        bullet("Tốt: …"), bullet("Chưa tốt: …"),
        h("Việc phòng ngừa"),
        table(["Việc", "Người phụ trách", "Hạn"], [["", "", ""], ["", "", ""]]))

    add("Kỹ thuật & Sản phẩm", "🚢 Ghi chú phát hành",
        callout("**Phiên bản:** …   **Ngày phát hành:** {{ngay}}", "success"),
        h("Có gì mới"),
        bullet("✨ …"), bullet("✨ …"),
        h("Cải thiện"),
        bullet("⚡ …"),
        h("Đã sửa lỗi"),
        bullet("🐞 …"),
        h("Lưu ý khi nâng cấp"),
        callout("Thay đổi không tương thích, bước di trú dữ liệu, tính năng bị gỡ…", "warning"))

    add("Kỹ thuật & Sản phẩm", "🧪 Kế hoạch kiểm thử",
        callout("**Tính năng:** …   **Người kiểm:** {{nguoi_tao}}   **Môi trường:** …", "note"),
        h("Phạm vi"),
        bullet("Kiểm: …"), bullet("Không kiểm: …"),
        h("Ca kiểm thử"),
        table(["#", "Điều kiện", "Thao tác", "Kết quả mong đợi", "Đạt?"],
              [["1", "", "", "", "☐"], ["2", "", "", "", "☐"], ["3", "", "", "", "☐"]]),
        h("Lỗi tìm được"),
        table(["Lỗi", "Mức độ", "Người sửa", "Trạng thái"], [["", "", "", "Mới"]]))

    # ---------------------------------------------------------------- Marketing & Bán hàng
    add("Marketing & Bán hàng", "📅 Lịch nội dung",
        callout("Tuần nào cũng có thứ để đăng nhờ có lịch — đừng viết tối trước ngày đăng.", "note"),
        table(["Ngày đăng", "Kênh", "Chủ đề", "Dạng", "Người viết", "Trạng thái"],
              [["", "Facebook", "", "Bài ngắn", "", "Ý tưởng"], ["", "Blog", "", "Bài dài", "", "Đang viết"], ["", "Email", "", "Bản tin", "", "Chờ duyệt"], ["", "TikTok", "", "Video", "", "Ý tưởng"]]),
        h("Ngân hàng ý tưởng"),
        bullet(""), bullet(""))

    add("Marketing & Bán hàng", "📢 Kế hoạch chiến dịch",
        callout("**Chiến dịch:** …   **Thời gian:** …   **Ngân sách:** …   **Phụ trách:** {{nguoi_tao}}", "note"),
        h("Mục tiêu"),
        table(["Mục tiêu", "Chỉ số", "Mục tiêu số"], [["Nhận biết", "Lượt tiếp cận", ""], ["Quan tâm", "Lượt nhấp", ""], ["Chuyển đổi", "Đơn / đăng ký", ""]]),
        h("Đối tượng"),
        p("Họ là ai, đang gặp gì, đọc ở đâu?"),
        h("Thông điệp chính"),
        quote("Một câu mà khách hàng nhớ sau khi nhìn thấy."),
        h("Kênh và ngân sách"),
        table(["Kênh", "Việc", "Ngân sách", "Phụ trách"], [["", "", "", ""], ["", "", "", ""]]),
        h("Kết quả sau chiến dịch"),
        p(""))

    add("Marketing & Bán hàng", "🧲 Theo dõi khách hàng tiềm năng",
        callout("Cập nhật cột “Bước tiếp” sau MỖI lần liên hệ. Khách không có bước tiếp là khách đang rơi mất.", "warning"),
        table(["Khách hàng", "Liên hệ", "Nguồn", "Giai đoạn", "Giá trị dự kiến", "Bước tiếp", "Ngày"],
              [["", "", "", "Mới", "", "", ""], ["", "", "", "Đã gọi", "", "", ""], ["", "", "", "Báo giá", "", "", ""]]),
        h("Quy ước giai đoạn"),
        bullet("Mới → Đã gọi → Gặp mặt → Báo giá → Chốt / Mất"))

    # ---------------------------------------------------------------- Nhân sự
    add("Nhân sự", "🧑‍💼 Mô tả vị trí tuyển dụng",
        callout("**Vị trí:** …   **Phòng:** …   **Báo cáo cho:** …   **Địa điểm:** …   **Cập nhật:** {{ngay}}", "note"),
        h("Vì sao vị trí này tồn tại"),
        p("Một đoạn nói công việc giải quyết vấn đề gì cho công ty."),
        h("Bạn sẽ làm"),
        bullet("…"), bullet("…"), bullet("…"),
        h("Chúng tôi tìm người"),
        table(["Bắt buộc", "Là điểm cộng"], [["…", "…"], ["…", "…"]]),
        h("Quy trình tuyển"),
        num("Sàng lọc hồ sơ"), num("Phỏng vấn đầu"), num("Bài thực hành nhỏ"), num("Phỏng vấn cuối"), num("Đề nghị"),
        h("Quyền lợi"),
        bullet("…"))

    add("Nhân sự", "📝 Phiếu phỏng vấn",
        callout("**Ứng viên:** …   **Vị trí:** …   **Người phỏng vấn:** {{nguoi_tao}}   **Ngày:** {{ngay}}", "note"),
        h("Chấm theo tiêu chí (1–5)"),
        table(["Tiêu chí", "Điểm", "Bằng chứng cụ thể"], [["Chuyên môn", "", ""], ["Giải quyết vấn đề", "", ""], ["Giao tiếp", "", ""], ["Hợp văn hoá nhóm", "", ""]]),
        h("Câu hỏi đã hỏi"),
        bullet("…"),
        h("Điểm nổi bật / điều còn băn khoăn"),
        toggle("Nổi bật", [p("")]), toggle("Băn khoăn", [p("")]),
        h("Đề xuất"),
        callout("☐ Mời tiếp   ☐ Cân nhắc   ☐ Không phù hợp — ghi lý do bằng sự việc, không bằng cảm giác.", "warning"))

    add("Nhân sự", "🌱 Kế hoạch phát triển cá nhân",
        callout("**Người học:** {{nguoi_tao}}   **Quản lý:** …   **Giai đoạn:** …   **Lập:** {{ngay}}", "note"),
        h("Tôi muốn đi tới đâu"),
        p("Một đến hai năm nữa tôi muốn làm vai trò gì, giỏi điều gì?"),
        h("Kỹ năng cần phát triển"),
        table(["Kỹ năng", "Hiện tại (1–5)", "Cần đạt", "Cách học", "Hạn"], [["", "", "", "", ""], ["", "", "", "", ""]]),
        h("Rà soát mỗi quý"),
        todo("Quý 1:"), todo("Quý 2:"), todo("Quý 3:"), todo("Quý 4:"))

    # ---------------------------------------------------------------- Học tập
    add("Học tập", "📖 Ghi chép Cornell",
        callout("**Môn:** …   **Bài:** …   **Ngày:** {{ngay}}", "note"),
        table(["Gợi nhớ (viết SAU buổi học)", "Ghi chép (viết TRONG buổi học)"],
              [["Câu hỏi, từ khoá", "Ý chính, ví dụ, công thức"], ["", ""], ["", ""], ["", ""]]),
        h("Tóm tắt bằng lời của mình"),
        p("Hai, ba câu: bài này nói gì và liên hệ với điều đã biết ra sao?"),
        h("Công thức"),
        math("a^2 + b^2 = c^2"))

    add("Học tập", "🗓️ Kế hoạch ôn thi",
        callout("**Môn thi:** …   **Ngày thi:** …   **Điểm mục tiêu:** …", "warning"),
        h("Chủ đề cần ôn"),
        table(["Chủ đề", "Mức tự tin (1–5)", "Ôn lần 1", "Ôn lần 2", "Làm đề"], [["", "", "☐", "☐", "☐"], ["", "", "☐", "☐", "☐"], ["", "", "☐", "☐", "☐"]]),
        h("Lịch ôn theo tuần"),
        table(["Tuần", "Chủ đề", "Giờ/ngày"], [["-3", "", ""], ["-2", "", ""], ["-1", "", ""], ["Tuần thi", "Chỉ ôn lại, ngủ đủ", ""]]),
        h("Sai ở đâu thì ghi vào đây"),
        bullet("…"))

    add("Học tập", "🏆 Hồ sơ học bổng",
        callout("**Học bổng:** …   **Hạn nộp:** …   **Cập nhật:** {{ngay}}", "warning"),
        h("Hồ sơ cần chuẩn bị"),
        todo("Đơn / thư xin học bổng"), todo("Bảng điểm"), todo("Thư giới thiệu (2)"), todo("Chứng chỉ ngoại ngữ"), todo("Bài luận cá nhân"),
        h("Bài luận: dàn ý"),
        num("Câu chuyện mở đầu"), num("Điều đã làm, đo bằng kết quả"), num("Vì sao học bổng này"), num("Sẽ đóng góp lại thế nào"),
        h("Theo dõi nộp"),
        table(["Học bổng", "Hạn", "Đã nộp", "Kết quả"], [["", "", "☐", ""], ["", "", "☐", ""]]))

    add("Học tập", "🧑‍🏫 Giáo án một buổi",
        callout("**Bài:** …   **Lớp:** …   **Thời lượng:** …   **Ngày dạy:** {{ngay}}", "note"),
        h("Mục tiêu: học sinh làm được gì sau buổi này"),
        bullet("…"), bullet("…"),
        h("Diễn tiến"),
        table(["Phút", "Hoạt động", "Cách làm", "Chuẩn bị"], [["0–5", "Khởi động", "", ""], ["5–25", "Giảng và ví dụ", "", ""], ["25–40", "Thực hành", "", ""], ["40–45", "Tổng kết", "", ""]]),
        h("Kiểm tra mức hiểu"),
        p("Câu hỏi nhanh cuối buổi: …"),
        toggle("Rút kinh nghiệm sau buổi dạy", [p("")]))

    add("Học tập", "💼 Theo dõi ứng tuyển việc làm",
        callout("Mỗi lần gửi hồ sơ ghi ngay một dòng. Sau 7 ngày chưa có tin thì nhắn hỏi thăm.", "note"),
        table(["Công ty", "Vị trí", "Ngày nộp", "Giai đoạn", "Người liên hệ", "Bước tiếp"],
              [["", "", "", "Đã nộp", "", ""], ["", "", "", "Phỏng vấn", "", ""], ["", "", "", "Đề nghị", "", ""]]),
        h("Câu chuyện của tôi"),
        p("Ba câu chuyện thành tích, mỗi câu theo mẫu: bối cảnh → việc tôi làm → kết quả."),
        h("Câu hỏi hay gặp"),
        toggle("Hãy giới thiệu về bản thân", [p("")]), toggle("Điểm yếu của bạn là gì?", [p("")]))

    add("Học tập", "📚 Kế hoạch học kỳ",
        callout("Lập ngày {{ngay}} bởi {{nguoi_tao}}. Xem lại mỗi tuần.", "note"),
        h("Môn học"),
        table(["Môn", "Tín chỉ", "Giảng viên", "Lịch học", "Thi"], [["", "", "", "", ""], ["", "", "", "", ""], ["", "", "", "", ""]]),
        h("Mục tiêu điểm"),
        bullet("…"),
        h("Mốc quan trọng"),
        table(["Ngày", "Việc"], [["", "Nộp đồ án"], ["", "Giữa kỳ"], ["", "Cuối kỳ"]]))

    # ---------------------------------------------------------------- Cuộc sống
    add("Cuộc sống", "💰 Ngân sách tháng",
        callout("Quy tắc 50/30/20 để bắt đầu: 50% nhu cầu, 30% mong muốn, 20% tiết kiệm.", "note"),
        h("Thu nhập"),
        table(["Nguồn", "Số tiền"], [["Lương", ""], ["Khác", ""], ["**Tổng**", ""]]),
        h("Chi tiêu"),
        table(["Khoản", "Dự kiến", "Thực tế", "Chênh"],
              [["Nhà ở", "", "", ""], ["Ăn uống", "", "", ""], ["Đi lại", "", "", ""], ["Học tập", "", "", ""], ["Giải trí", "", "", ""], ["Khác", "", "", ""]]),
        h("Tiết kiệm"),
        todo("Chuyển tiết kiệm ngay khi nhận lương"), todo("Quỹ khẩn cấp (3–6 tháng chi tiêu)"),
        h("Nhìn lại"),
        p("Khoản nào vượt, vì sao?"))

    add("Cuộc sống", "✈️ Lịch trình du lịch",
        callout("**Đi đâu:** …   **Từ:** …   **Đến:** …   **Đi cùng:** …", "note"),
        h("Trước chuyến đi"),
        todo("Giấy tờ (hộ chiếu, căn cước)"), todo("Đặt vé"), todo("Đặt chỗ ở"), todo("Bảo hiểm du lịch"), todo("Đổi tiền / thẻ"),
        h("Lịch trình"),
        table(["Ngày", "Buổi sáng", "Buổi chiều", "Buổi tối", "Chỗ ở"], [["Ngày 1", "", "", "", ""], ["Ngày 2", "", "", "", ""], ["Ngày 3", "", "", "", ""]]),
        h("Ngân sách"),
        table(["Khoản", "Dự kiến", "Thực tế"], [["Vé", "", ""], ["Chỗ ở", "", ""], ["Ăn uống", "", ""], ["Tham quan", "", ""]]),
        h("Danh sách mang theo"),
        todo(""), todo(""), todo(""))

    add("Cuộc sống", "🍲 Thực đơn tuần",
        table(["", "Sáng", "Trưa", "Tối"], [["Thứ Hai", "", "", ""], ["Thứ Ba", "", "", ""], ["Thứ Tư", "", "", ""], ["Thứ Năm", "", "", ""], ["Thứ Sáu", "", "", ""], ["Thứ Bảy", "", "", ""], ["Chủ nhật", "", "", ""]]),
        h("Danh sách đi chợ"),
        todo("Rau củ"), todo("Thịt cá"), todo("Trứng sữa"), todo("Gia vị"), todo("Khác"),
        callout("Nấu một lần, ăn hai bữa: chọn món có thể làm sẵn vào Chủ nhật.", "success"))

    add("Cuộc sống", "📚 Sách đã đọc và muốn đọc",
        h("Đang đọc"),
        table(["Sách", "Tác giả", "Bắt đầu", "Trang hiện tại"], [["", "", "", ""]]),
        h("Muốn đọc"),
        table(["Sách", "Tác giả", "Vì sao", "Ưu tiên"], [["", "", "", ""], ["", "", "", ""]]),
        h("Đã đọc"),
        table(["Sách", "Điểm (1–5)", "Điều đọng lại"], [["", "", ""], ["", "", ""]]),
        quote("Ghi lại một câu tâm đắc nhất của mỗi cuốn ngay khi đọc xong."))

    add("Cuộc sống", "🏃 Nhật ký tập luyện",
        callout("**Mục tiêu:** …   **Bắt đầu:** {{ngay}}", "success"),
        table(["Ngày", "Bài tập", "Thời lượng", "Cường độ (1–5)", "Cảm giác"],
              [["", "", "", "", ""], ["", "", "", "", ""], ["", "", "", "", ""], ["", "", "", "", ""]]),
        h("Số đo hàng tháng"),
        table(["Tháng", "Cân nặng", "Vòng eo", "Ghi chú"], [["", "", "", ""], ["", "", "", ""]]),
        h("Giấc ngủ và nước uống"),
        bullet("Ngủ ≥ 7 tiếng"), bullet("Uống đủ 2 lít nước"))

    # ---------------------------------------------------------------- Làm tự do
    add("Làm tự do", "🧾 Hoá đơn",
        callout("**Hoá đơn số:** …   **Ngày:** {{ngay}}   **Hạn thanh toán:** …", "note"),
        table(["Từ", "Gửi tới"], [["{{nguoi_tao}}", "Tên khách hàng"], ["Địa chỉ, mã số thuế", "Địa chỉ, mã số thuế"]]),
        h("Hạng mục"),
        table(["Mô tả", "Số lượng", "Đơn giá", "Thành tiền"], [["", "1", "", ""], ["", "1", "", ""], ["", "1", "", ""]]),
        table(["", ""], [["Cộng", ""], ["Thuế (nếu có)", ""], ["**Tổng cần thanh toán**", ""]]),
        h("Thanh toán"),
        p("Ngân hàng: …  Số tài khoản: …  Nội dung chuyển khoản: số hoá đơn."),
        callout("Quá hạn 7 ngày: nhắn nhắc nhẹ; 14 ngày: gọi điện.", "warning"))

    add("Làm tự do", "📄 Đề xuất dịch vụ",
        callout("**Gửi:** tên khách   **Từ:** {{nguoi_tao}}   **Ngày:** {{ngay}}   **Có hiệu lực:** 14 ngày", "note"),
        h("Hiểu về nhu cầu của bạn"),
        p("Nhắc lại bằng lời của khách: họ đang cần gì và vì sao quan trọng."),
        h("Đề xuất"),
        bullet("Việc sẽ làm: …"), bullet("Sản phẩm bàn giao: …"), bullet("Không bao gồm: …"),
        h("Tiến độ"),
        table(["Giai đoạn", "Thời gian", "Bàn giao"], [["", "", ""], ["", "", ""]]),
        h("Chi phí"),
        table(["Hạng mục", "Chi phí"], [["", ""], ["", ""], ["**Tổng**", ""]]),
        h("Bước tiếp theo"),
        num("Hai bên thống nhất phạm vi"), num("Ký thoả thuận, đặt cọc"), num("Bắt đầu"))

    add("Làm tự do", "⏱️ Theo dõi giờ làm",
        callout("Ghi giờ ngay khi làm xong, đừng đợi cuối tuần mới nhớ.", "note"),
        table(["Ngày", "Khách hàng / Dự án", "Việc", "Giờ", "Tính phí?"],
              [["", "", "", "", "☑"], ["", "", "", "", "☑"], ["", "", "", "", "☐"], ["", "", "", "", "☑"]]),
        h("Tổng kết tuần"),
        table(["Dự án", "Giờ", "Giá/giờ", "Thành tiền"], [["", "", "", ""], ["", "", "", ""]]))

    return T
