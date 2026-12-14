"""Sinh `templates.sql`: bộ mẫu trang của bản demo VietNotion.

Mẫu viết ở đây dưới dạng dữ liệu, chạy `python3 tools/demo/templates.py` để sinh lại SQL. Sửa
nội dung mẫu ở tệp này, không sửa `templates.sql` bằng tay.

Mỗi khối là một dòng Markdown nhẹ, đúng như `page_blocks.content` lưu (xem
`web/src/editor/serialize.ts`): tiêu đề `# …`, danh sách `- …`, bảng `| a | b |`. Khối nhấn
mạnh có bốn mức màu: note (xanh), warning (vàng), danger (đỏ), success (lục). Không có chia
cột hay ảnh bìa — bố cục dựa vào khối nhấn mạnh màu, bảng và khối gấp mở.

Mẫu được gắn vào trang "Mẫu dùng chung" của không gian đầu tiên, người tạo là An.
"""

import json
from pathlib import Path


def h(text, level=2):
    return ("heading", f"{'#' * level} {text}", {"level": level})


def p(text):
    return ("paragraph", text, {})


def bullet(text):
    return ("bulleted_list", f"- {text}", {})


def num(text):
    return ("numbered_list", f"- {text}", {"index": 1})


def todo(text, done=False):
    return ("todo", f"- {text}", {"checked": done})


def callout(text, level="note"):
    return ("callout", text, {"level": level})


def quote(text):
    return ("quote", f"> {text}", {})


def divider():
    return ("divider", "---", {})


def toggle(text, children):
    return ("toggle", text, {"collapsed": True}, children)


def table(header, rows):
    """Bảng: hàng tiêu đề, hàng phân cách, rồi các hàng dữ liệu — mỗi hàng một khối."""
    cells = lambda values: "| " + " | ".join(values) + " |"
    blocks = [("table", cells(header), {"row": 0}),
              ("table", cells(["---"] * len(header)), {"separator": True})]
    blocks += [("table", cells(row), {"row": i + 1}) for i, row in enumerate(rows)]
    return blocks


def flat(*items):
    out = []
    for item in items:
        out.extend(item if isinstance(item, list) else [item])
    return out


HOURS = [f"{hour}:00" for hour in range(8, 19)]
DAYS = ["Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Cuối tuần"]

TEMPLATES = [
    {
        "title": "📋 Biên bản họp",
        "blocks": flat(
            callout("**Thời gian:** …   **Địa điểm:** …   **Chủ trì:** …   **Thư ký:** …", "note"),
            h("Thành phần tham dự"),
            table(["Họ tên", "Vai trò", "Có mặt"], [["", "", "☐"], ["", "", "☐"], ["", "", "☐"]]),
            h("Nội dung trao đổi"),
            num("Vấn đề thứ nhất: …"),
            num("Vấn đề thứ hai: …"),
            h("Quyết định"),
            callout("Ghi rõ điều đã chốt, ai chốt. Cái gì chưa chốt thì để ở mục Việc sau họp.", "success"),
            bullet("…"),
            h("Việc sau họp"),
            table(["Việc", "Người phụ trách", "Hạn", "Trạng thái"],
                  [["", "", "", "Chưa làm"], ["", "", "", "Chưa làm"]]),
        ),
    },
    {
        "title": "🗓️ Kế hoạch ngày",
        "blocks": flat(
            callout("**Hôm nay tập trung vào:** một việc quan trọng nhất, viết ra trước khi mở email.", "warning"),
            h("Ba việc ưu tiên"),
            num(""), num(""), num(""),
            h("Việc cần làm"),
            todo(""), todo(""), todo(""), todo(""), todo(""),
            h("Lịch trong ngày"),
            table(["Giờ", "Việc"], [[hour, ""] for hour in HOURS]),
            h("Ghi chú"),
            p(""),
            h("Cuối ngày nhìn lại"),
            toggle("Điều làm tốt hôm nay", [p("")]),
            toggle("Điều sẽ làm khác ngày mai", [p("")]),
        ),
    },
    {
        "title": "📆 Kế hoạch tuần",
        "blocks": flat(
            callout("**Mục tiêu tuần:** …", "note"),
            *[[h(day, 3), todo(""), todo(""), todo("")] for day in DAYS],
            divider(),
            quote("Cuối tuần: chuyển việc chưa xong sang tuần sau, đừng xoá."),
        ),
    },
    {
        "title": "✅ Theo dõi thói quen",
        "blocks": flat(
            callout("Đánh ☑ vào ô mỗi ngày làm được. Đều đặn quan trọng hơn hoàn hảo.", "success"),
            table(["Thói quen", "T2", "T3", "T4", "T5", "T6", "T7", "CN"],
                  [[name] + ["☐"] * 7 for name in
                   ["Đọc sách 20 phút", "Tập thể dục", "Uống đủ nước", "Viết nhật ký", "Ngủ đủ 8 tiếng"]]),
            h("Ghi chú tuần"),
            p(""),
        ),
    },
    {
        "title": "🚀 Kế hoạch dự án",
        "blocks": flat(
            callout("**Mục tiêu:** dự án này xong thì điều gì khác đi? Viết một câu đo được.", "note"),
            h("Phạm vi"),
            bullet("**Làm:** …"),
            bullet("**Không làm:** …"),
            h("Mốc thời gian"),
            table(["Mốc", "Hạn", "Người phụ trách", "Trạng thái"],
                  [["Chốt yêu cầu", "", "", "Chưa làm"], ["Bản chạy thử", "", "", "Chưa làm"],
                   ["Bàn giao", "", "", "Chưa làm"]]),
            h("Rủi ro"),
            table(["Rủi ro", "Mức", "Cách xử lý"], [["", "Cao / Vừa / Thấp", ""]]),
            h("Người liên quan"),
            table(["Họ tên", "Vai trò", "Cần biết gì"], [["", "", ""]]),
        ),
    },
    {
        "title": "👋 Onboarding nhân viên mới",
        "blocks": flat(
            callout("Chào mừng bạn tới công ty! Trang này là việc của tuần đầu tiên — làm theo thứ tự.", "success"),
            h("Ngày đầu tiên"),
            todo("Nhận máy và tài khoản"),
            todo("Đọc Sổ tay nhân viên"),
            todo("Gặp người hướng dẫn"),
            h("Tài khoản cần có"),
            table(["Hệ thống", "Ai cấp", "Đã có"],
                  [["Email công ty", "Bộ phận kỹ thuật", "☐"], ["VietNotion", "Quản trị không gian", "☐"],
                   ["Chấm công", "Nhân sự", "☐"]]),
            h("Người cần gặp"),
            table(["Họ tên", "Vai trò", "Gặp để làm gì"], [["", "Người hướng dẫn", ""], ["", "Quản lý trực tiếp", ""]]),
            h("Hỏi đáp thường gặp"),
            toggle("Nghỉ phép thế nào?", [p("Xem trang Quy trình nghỉ phép.")]),
            toggle("Hỏi ai khi máy hỏng?", [p("Bộ phận kỹ thuật, qua kênh hỗ trợ.")]),
        ),
    },
    {
        "title": "📊 Báo cáo tuần",
        "blocks": flat(
            callout("**Tuần:** …   **Người viết:** …", "note"),
            h("Đã xong"),
            bullet(""),
            h("Đang làm"),
            table(["Việc", "Tiến độ", "Dự kiến xong"], [["", "0%", ""]]),
            h("Vướng, cần quyết định"),
            callout("Mỗi dòng một việc cần người khác quyết, ghi rõ cần ai.", "danger"),
            bullet(""),
            h("Tuần sau"),
            todo(""),
        ),
    },
    {
        "title": "🎨 Hệ thống thiết kế",
        "blocks": flat(
            callout("Nơi gom tài nguyên và thành phần giao diện mà thiết kế và lập trình dùng chung — một nguồn duy nhất.", "note"),
            h("Kiểu chữ"),
            table(["Cấp", "Cỡ", "Độ đậm", "Dùng cho"],
                  [["Tiêu đề 1", "32px", "700", "Tên trang"], ["Tiêu đề 2", "24px", "600", "Mục lớn"],
                   ["Thân", "16px", "400", "Nội dung"], ["Chú thích", "13px", "400", "Ghi chú, nhãn"]]),
            h("Màu"),
            table(["Tên", "Mã màu", "Dùng cho"],
                  [["Nền", "#0a0a0a", "Nền ứng dụng"], ["Thanh bên", "#171717", "Điều hướng"],
                   ["Chữ", "#f0f0f0", "Nội dung chính"], ["Chữ phụ", "#acacac", "Gợi ý, nhãn"],
                   ["Nhấn AI", "#a78bfa", "Mọi thứ liên quan trợ lý AI"]]),
            h("Khoảng cách"),
            table(["Bậc", "Giá trị", "Dùng cho"], [["1", "4px", "Trong nút"], ["2", "8px", "Giữa các phần tử"], ["3", "16px", "Giữa các khối"]]),
            h("Thành phần"),
            bullet("**Nút:** chính, phụ, chỉ biểu tượng"),
            bullet("**Ô nhập:** chữ, tìm kiếm, chọn"),
            bullet("**Thẻ, hộp thoại, menu thả xuống**"),
            h("Biểu tượng"),
            p("Liệt kê bộ biểu tượng đang dùng và nguồn tải."),
        ),
    },
    {
        "title": "🧰 Thư viện tài nguyên UX/UI",
        "blocks": flat(
            toggle("Chào mừng tới thư viện! Bấm để xem cách dùng", [
                p("Mọi đường link \"để dành đọc sau\" gom về một chỗ: công cụ, bài viết, cảm hứng."),
                bullet("Thêm một dòng vào bảng Công cụ yêu thích khi gặp công cụ hay."),
                bullet("Mỗi trang con là một ngăn: Học tập, Công cụ, Cảm hứng, Ghi nháp."),
            ]),
            h("Công cụ yêu thích"),
            table(["Tên", "Dùng để", "Nhãn", "Liên kết"],
                  [["Figma", "Thiết kế giao diện", "Thiết kế", "figma.com"],
                   ["Coolors", "Tạo bảng màu", "Màu", "coolors.co"],
                   ["Contrast Checker", "Kiểm độ tương phản màu", "Trợ năng", "webaim.org"],
                   ["Google Fonts", "Chọn phông chữ", "Kiểu chữ", "fonts.google.com"]]),
            h("Danh sách kiểm tra thiết kế"),
            todo("Độ tương phản chữ đạt chuẩn"),
            todo("Dùng được bằng bàn phím"),
            todo("Hiển thị đúng ở màn hình điện thoại"),
            todo("Có trạng thái trống, đang tải, lỗi"),
        ),
        "children": [
            {"title": "📚 Học tập", "blocks": flat(
                callout("Bài viết, khoá học, tài liệu đáng đọc.", "note"),
                table(["Tiêu đề", "Loại", "Đã đọc"], [["", "Bài viết", "☐"]]))},
            {"title": "🛠️ Công cụ", "blocks": flat(
                table(["Tên", "Dùng để", "Miễn phí"], [["", "", "☐"]]))},
            {"title": "💡 Cảm hứng", "blocks": flat(
                p("Ảnh chụp màn hình và đường link những thiết kế đẹp gặp được."),
                bullet(""))},
            {"title": "🧠 Ghi nháp", "blocks": flat(p("Viết nhanh mọi ý tưởng, sắp xếp sau."))},
        ],
    },
    {
        "title": "📝 Ghi chép môn học",
        "blocks": flat(
            callout("**Môn:** …   **Buổi:** …   **Ngày:** …", "note"),
            h("Ý chính"),
            bullet(""),
            h("Công thức"),
            ("math", "E = mc^2", {}),
            h("Cần hỏi lại"),
            todo(""),
            toggle("Tóm tắt sau buổi học", [p("")]),
        ),
    },
    {
        "title": "🎓 Đồ án nhóm",
        "blocks": flat(
            callout("**Đề tài:** …   **Hạn nộp:** …", "warning"),
            h("Thành viên và phần việc"),
            table(["Tên", "Phần việc", "Hạn", "Xong"], [["", "", "", "☐"], ["", "", "", "☐"]]),
            h("Kiến trúc"),
            ("diagram", "graph TD\n  A[Giao diện] --> B[Máy chủ]\n  B --> C[(Cơ sở dữ liệu)]", {"engine": "mermaid"}),
            h("Nhật ký tiến độ"),
            bullet(""),
        ),
    },
]


# Nhóm của các mẫu viết sẵn ở trên (các mẫu trong `more_templates.py` tự mang nhóm của mình).
CATEGORY_OF = {
    "📋 Biên bản họp": "Công việc",
    "🗓️ Kế hoạch ngày": "Cuộc sống",
    "📆 Kế hoạch tuần": "Cuộc sống",
    "✅ Theo dõi thói quen": "Cuộc sống",
    "🚀 Kế hoạch dự án": "Dự án",
    "👋 Onboarding nhân viên mới": "Nhân sự",
    "📊 Báo cáo tuần": "Công việc",
    "🎨 Hệ thống thiết kế": "Thiết kế",
    "🧰 Thư viện tài nguyên UX/UI": "Thiết kế",
    "📝 Ghi chép môn học": "Học tập",
    "🎓 Đồ án nhóm": "Học tập",
}


def sql_text(value):
    return "'" + value.replace("'", "''") + "'"


def emit_blocks(var, blocks, lines):
    """Ghi các khối của trang `var`; khối gấp mở có khối con thì nối qua `parent_block_id`."""
    for position, block in enumerate(blocks, start=1):
        kind, content, props = block[:3]
        children = block[3] if len(block) > 3 else []
        insert = (f"INSERT INTO page_blocks(page_id, content, block_type, position, props) "
                  f"VALUES ({var}, {sql_text(content)}, '{kind}', {position}, "
                  f"{sql_text(json.dumps(props, ensure_ascii=False))}::jsonb)")
        if not children:
            lines.append(f"  {insert};")
            continue
        lines.append(f"  {insert} RETURNING id INTO blk;")
        for child_position, child in enumerate(children, start=1):
            ckind, ccontent, cprops = child[:3]
            lines.append(
                f"  INSERT INTO page_blocks(page_id, content, block_type, position, props, parent_block_id) "
                f"VALUES ({var}, {sql_text(ccontent)}, '{ckind}', {child_position}, "
                f"{sql_text(json.dumps(cprops, ensure_ascii=False))}::jsonb, blk);")


def all_templates():
    from more_templates import build

    base = [dict(t, category=t.get("category") or CATEGORY_OF.get(t["title"], "Công việc")) for t in TEMPLATES]
    more = build(h, p, bullet, num, todo, callout, quote, divider, toggle, table, flat,
                 lambda latex: ("math", latex, {}), lambda code, props: ("diagram", code, props))
    titles = [t["title"] for t in base + more]
    assert len(titles) == len(set(titles)), "tên mẫu bị trùng"
    return base + more


def json_blocks(blocks):
    out = []
    for block in blocks:
        kind, content, props = block[:3]
        item = {"type": kind, "content": content, "props": props}
        if len(block) > 3:
            item["children"] = [{"type": c[0], "content": c[1], "props": c[2]} for c in block[3]]
        out.append(item)
    return out


def main():
    templates = all_templates()
    lines = [
        "-- SINH RA TỪ tools/demo/templates.py — sửa ở đó rồi chạy lại, đừng sửa tay tệp này.",
        "-- Chạy sau seed.sql: thêm bộ mẫu vào trang \"Mẫu dùng chung\" của không gian đầu tiên.",
        "-- Mẫu cũ (nếu có) được gỡ khỏi thư viện bằng is_template = false, trang vẫn giữ nguyên.",
        "DO $$",
        "DECLARE",
        "  author bigint; space bigint; shelf bigint; tpl bigint; sub bigint; blk bigint;",
        "BEGIN",
        "  SELECT id INTO author FROM users WHERE subject = 'dev:An';",
        "  SELECT id INTO space FROM workspaces ORDER BY id LIMIT 1;",
        "  SELECT id INTO shelf FROM pages",
        "   WHERE workspace_id = space AND parent_id IS NULL AND title = 'Mẫu dùng chung' LIMIT 1;",
        "  IF author IS NULL OR shelf IS NULL THEN",
        "    RAISE EXCEPTION 'Cần chạy seed.sql trước: thiếu người dùng An hoặc trang Mẫu dùng chung';",
        "  END IF;",
        "  UPDATE pages SET is_template = false WHERE workspace_id = space AND is_template;",
    ]
    for template in templates:
        lines.append(f"  -- {template['title']}")
        lines.append(
            "  INSERT INTO pages(workspace_id, parent_id, title, inherit_permissions, created_by, is_template, template_category) "
            f"VALUES (space, shelf, {sql_text(template['title'])}, true, author, true, {sql_text(template['category'])}) RETURNING id INTO tpl;")
        emit_blocks("tpl", template["blocks"], lines)
        for child in template.get("children", []):
            lines.append(
                "  INSERT INTO pages(workspace_id, parent_id, title, inherit_permissions, created_by, is_template) "
                f"VALUES (space, tpl, {sql_text(child['title'])}, true, author, true) RETURNING id INTO sub;")
            emit_blocks("sub", child["blocks"], lines)
    lines += ["END $$;", ""]
    out = Path(__file__).with_name("templates.sql")
    out.write_text("\n".join(lines), encoding="utf-8")
    print(f"đã ghi {out} ({len(templates)} mẫu)")
    # Bộ mẫu máy chủ nhúng và dựng sẵn cho không gian mới (nguồn duy nhất là tệp này).
    starter = Path(__file__).resolve().parents[2] / "vietnotion/crates/server/src/pages/starter_templates.json"
    payload = [
        {
            "title": t["title"],
            "category": t["category"],
            "blocks": json_blocks(t["blocks"]),
            "children": [{"title": c["title"], "blocks": json_blocks(c["blocks"])} for c in t.get("children", [])],
        }
        for t in templates
    ]
    starter.write_text(json.dumps(payload, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"đã ghi {starter}")


if __name__ == "__main__":
    main()
