#!/usr/bin/env node
/**
 * Gieo nội dung mẫu cho VietNotion để xem thử từng tính năng.
 *
 *   node tools/demo-seed/seed.mjs [--base http://127.0.0.1:3000] [--reset]
 *
 * Máy chủ phải đang chạy với `VIETNOTION_DEV_AUTH=true`. Chạy lại nhiều lần được: mặc định
 * script bỏ qua nếu không gian mẫu đã có, `--reset` thì xoá rồi gieo lại.
 *
 * Mỗi trang ở đây tồn tại để soi một tính năng có trong đặc tả, không phải để trông cho đẹp.
 */

const base = argOf("--base") ?? "http://127.0.0.1:3000";
const reset = process.argv.includes("--reset");
const WORKSPACE = "Demo VietNotion";

function argOf(flag) {
  const i = process.argv.indexOf(flag);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

let token = null;

async function call(method, path, body) {
  const res = await fetch(base + path, {
    method,
    headers: {
      ...(body === undefined ? {} : { "content-type": "application/json" }),
      ...(token ? { authorization: `Bearer ${token}` } : {}),
    },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(`${method} ${path} -> ${res.status} ${text.slice(0, 200)}`);
  return text ? JSON.parse(text) : null;
}

/** Một hàng bảng. BlockNote lưu mỗi hàng thành một khối `table` chứa Markdown của hàng đó. */
const row = (cells, index) => ({ type: "table", content: `| ${cells.join(" | ")} |`, props: { row: index } });
const sep = (n) => ({ type: "table", content: `| ${Array(n).fill("---").join(" | ")} |`, props: { separator: true } });
const p = (content, props = {}) => ({ type: "paragraph", content, props });
const h = (content, level) => ({ type: "heading", content, props: { level } });
const bullet = (content) => ({ type: "bulleted_list", content, props: {} });
const todo = (content, checked = false) => ({ type: "todo", content, props: { checked } });

async function page(workspace, title, blocks, parent) {
  const created = parent
    ? await call("POST", `/api/pages/${parent}/children`, { title })
    : await call("POST", `/api/workspaces/${workspace}/pages`, { title });
  for (const block of blocks) {
    await call("POST", `/api/pages/${created.id}/content`, {
      type: block.type,
      content: block.content,
      props: block.props ?? {},
    });
  }
  return created.id;
}

async function main() {
  const login = await call("POST", "/api/auth/login", {
    subject: "demo",
    email: "demo@vietnotion.test",
    display_name: "Người dùng demo",
  });
  token = login.token;

  const existing = (await call("GET", "/api/workspaces")).workspaces.find((w) => w.name === WORKSPACE);
  if (existing && !reset) {
    console.log(`Không gian "${WORKSPACE}" đã có (id=${existing.id}). Dùng --reset để gieo lại.`);
    return;
  }
  if (existing && reset) {
    for (const root of (await call("GET", `/api/workspaces/${existing.id}/pages`)).pages) {
      await call("DELETE", `/api/pages/${root.id}/trash`);
      await call("DELETE", `/api/pages/${root.id}/purge`);
    }
    console.log(`Đã dọn không gian cũ (id=${existing.id}).`);
  }
  const ws = existing ?? (await call("POST", "/api/workspaces", { name: WORKSPACE }));

  const home = await page(ws.id, "Bắt đầu ở đây", [
    { type: "callout", content: "Đây là dữ liệu mẫu. Mỗi trang con soi một tính năng của VietNotion.", props: { level: "note" } },
    p("Mở từng trang bên trái để xem. Trong trang, gõ / để mở danh sách lệnh."),
    h("Thử nhanh", 2),
    bullet("Gõ không dấu vào ô tìm kiếm, ví dụ “bien ban hop” hoặc “hoc may”."),
    bullet("Trong trang, gõ / rồi gõ tiếp “tieu” để lọc ra lệnh Tiêu đề."),
    bullet("Di chuột vào mép trái một khối để thấy tay kéo và nút cộng."),
  ]);

  await page(ws.id, "Khối và định dạng", [
    p("Trang này chứa đủ các kiểu khối mà đợt MVP hỗ trợ."),
    h("Tiêu đề cấp hai", 2),
    h("Tiêu đề cấp ba", 3),
    bullet("Danh sách gạch đầu dòng"),
    bullet("Mỗi khối có định danh riêng nên liên kết không gãy"),
    { type: "numbered_list", content: "Danh sách có số", props: {} },
    todo("Việc đã xong", true),
    todo("Việc chưa làm", false),
    { type: "quote", content: "Trích dẫn: phần khó nhất không nằm ở từng tính năng mà ở chỗ chúng gặp nhau.", props: {} },
    { type: "callout", content: "Khối nhấn mạnh mức cảnh báo.", props: { level: "warning" } },
    { type: "toggle", content: "Khối gấp mở — bấm để xem nội dung bên trong", props: { collapsed: false } },
    { type: "code", content: 'fn main() {\n    println!("Xin chào VietNotion");\n}', props: { language: "rust" } },
    { type: "math", content: "E = mc^2", props: {} },
    { type: "math", content: "\\frac{\\partial L}{\\partial w} = \\sum_i (y_i - \\hat{y}_i) x_i", props: {} },
    { type: "divider", content: "", props: {} },
    h("Bảng", 2),
    row(["Tính năng", "Đợt", "Trạng thái"], 0),
    sep(3),
    row(["Cây trang", "MVP", "Xong"], 1),
    row(["Tìm kiếm không dấu", "MVP", "Xong"], 2),
    row(["Sơ đồ Mermaid", "Beta", "Chưa làm"], 3),
  ], home);

  await page(ws.id, "Biên bản họp 10/12", [
    p("Thành phần: @AnhPT140, @LamTHH, @HuyVD31. Thư ký: @AnhPT140."),
    h("Quyết định", 2),
    row(["Nội dung", "Người phụ trách", "Hạn"], 0),
    sep(3),
    row(["Chốt kiến trúc web thay vì egui", "@AnhPT140", "11/12"], 1),
    row(["Xin tài liệu OIDC của F-Eco", "@HuyVD31", "12/12"], 2),
    h("Việc cần làm", 2),
    todo("Dán cột Technical lên sheet chung", true),
    todo("Mở pull request cho phần đặc tả", true),
    todo("Quyết định cho embed đi ra Internet qua cửa nào", false),
    { type: "callout", content: "Nhắc tên bằng @ chỉ gửi thông báo cho người có quyền xem trang.", props: { level: "note" } },
  ], home);

  await page(ws.id, "Tìm kiếm tiếng Việt", [
    p("Tìm kiếm khớp cả khi gõ không dấu, và ưu tiên tài liệu khớp đúng dấu."),
    h("Thử các truy vấn này", 2),
    bullet("“ha noi” tìm ra Hà Nội"),
    bullet("“da nang” tìm ra Đà Nẵng — chữ Đ coi như D"),
    bullet("“hoc may” xếp trên tài liệu chỉ có “học” và “máy” nằm rời nhau"),
    p("Hà Nội và Đà Nẵng là hai thành phố lớn. Nhóm nghiên cứu học máy và trí tuệ nhân tạo ở Đại học Công nghệ."),
    p("Ở trang khác chỉ nhắc tới việc học thuộc lòng và chiếc máy in, nên cụm rời phải xếp dưới."),
  ], home);

  await page(ws.id, "Che định danh trước khi gửi AI", [
    { type: "callout", content: "Mọi văn bản gửi cho mô hình ngôn ngữ đều đi qua PII Shield trước. Dữ liệu dưới đây là bịa.", props: { level: "warning" } },
    p("Nguyễn Văn An, CCCD 001203004567, điện thoại 0912345678, mã số thuế 0101243150."),
    p("Thử bôi đen đoạn trên rồi dùng trợ lý AI: phần định danh được thay bằng ký hiệu trước khi rời máy, và khôi phục lại ở kết quả."),
    h("Loại định danh nhận được", 2),
    bullet("Căn cước công dân, mã số thuế, bảo hiểm xã hội"),
    bullet("Số điện thoại, biển số xe, thư điện tử, tên người"),
    bullet("Cả dạng viết biến dạng: số đọc bằng chữ, tên viết không dấu"),
  ], home);

  await page(ws.id, "Ghi chép môn học", [
    p("Mẫu dành cho sinh viên. Dùng nút tạo từ mẫu để nhân bản cả cây trang."),
    h("Buổi 1 — Nhập môn", 2),
    bullet("Nội dung chính"),
    bullet("Thuật ngữ mới"),
    todo("Đọc tài liệu trước buổi sau", false),
    { type: "quote", content: "Chỗ chưa hiểu, hỏi lại ở buổi sau.", props: {} },
  ], home);

  const tree = await call("GET", `/api/workspaces/${ws.id}/pages`);
  const sub = await call("GET", `/api/pages/${tree.pages[0].id}/tree`);
  console.log(`Đã gieo vào "${WORKSPACE}" (id=${ws.id}): ${sub.count} trang.`);
  console.log(`Mở ${base} rồi chọn không gian "${WORKSPACE}".`);
}

main().catch((err) => {
  console.error("Gieo thất bại:", err.message);
  process.exit(1);
});
