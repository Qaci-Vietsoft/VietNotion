import type { TourStep } from "./Tour";

/**
 * Nội dung hai tour hướng dẫn: mỗi bước một câu, đủ các tính năng nổi bật. Bộ chọn trỏ vào lớp CSS
 * hoặc nhãn đang có trong giao diện; đổi tên lớp hay nhãn thì sửa ở đây, nếu không bước đó sẽ tự bị bỏ qua.
 */

/** Tour vỏ ứng dụng: mở lần đầu ở Trang chủ. */
export const APP_TOUR: TourStep[] = [
  {
    target: ".vn-search",
    title: "Tìm kiếm",
    body: <p>Gõ không dấu vẫn tìm ra, bấm kết quả là nhảy tới đúng đoạn.</p>,
  },
  {
    target: ".vn-side-scroll",
    title: "Cây trang",
    body: (
      <p>
        <b>Không gian chung</b> cả nhóm thấy, <b>Riêng tư</b> chỉ bạn thấy. Bấm <b>+</b> để thêm trang.
      </p>
    ),
  },
  {
    target: ".vn-quick",
    title: "Mẫu và xuất dữ liệu",
    body: (
      <p>
        <b>45 mẫu</b> tiếng Việt, nhập mẫu từ Notion; <b>xuất toàn bộ</b> ra Markdown bất cứ lúc nào.
      </p>
    ),
  },
  {
    target: ".vn-ai-fab",
    title: "Hỏi VietNotion",
    body: (
      <p>
        Hỏi trên chính tài liệu của bạn, trả lời có <b>dẫn nguồn</b>; tên, CCCD, số điện thoại được che trước khi gửi AI.
      </p>
    ),
  },
  {
    target: ".vn-tour-button",
    title: "Hướng dẫn",
    body: <p>Bấm đây để xem lại bất cứ lúc nào.</p>,
  },
];

/** Tour trang: mở lần đầu người dùng mở một trang. */
export const PAGE_TOUR: TourStep[] = [
  {
    target: ".vn-editor-wrap",
    title: "Gõ / để chèn khối",
    body: (
      <p>
        <b>Bảng dữ liệu</b> (bảng, kanban, lịch…), công thức, sơ đồ, <b>bảng vẽ tay</b>; gõ <kbd>@</kbd> để nhắc tên ai đó.
      </p>
    ),
  },
  {
    target: 'button[title="Nhận xét"]',
    title: "Nhận xét",
    body: <p>Nhận xét gắn vào từng khối, nhắc @ là người đó nhận thông báo.</p>,
  },
  {
    target: ".vn-share-button",
    title: "Chia sẻ",
    body: (
      <p>
        4 mức quyền, <b>sửa chung thời gian thực</b>, xuất bản ra web có mật khẩu và hạn dùng.
      </p>
    ),
  },
  {
    target: 'button[aria-label="Lịch sử"]',
    title: "Lịch sử",
    body: <p>Xem ai sửa gì và khôi phục bản cũ.</p>,
  },
  {
    target: 'button[aria-label="Thêm thao tác"]',
    title: "Thêm thao tác",
    body: (
      <p>
        <b>Trợ lý AI</b> viết tiếp, tóm tắt, dịch; gửi duyệt; nhập Word, CSV; xuất PDF, HTML.
      </p>
    ),
  },
];
