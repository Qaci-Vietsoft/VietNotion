import type { TourStep } from "./Tour";

/**
 * Nội dung hai tour hướng dẫn: ít bước, mỗi bước một câu. Bộ chọn trỏ vào lớp CSS hoặc nhãn
 * đang có trong giao diện; đổi tên lớp hay nhãn thì sửa ở đây, nếu không bước đó sẽ tự bị bỏ qua.
 */

/** Tour vỏ ứng dụng: mở lần đầu ở Trang chủ. */
export const APP_TOUR: TourStep[] = [
  {
    target: ".vn-search",
    title: "Tìm kiếm",
    body: <p>Gõ không dấu vẫn tìm ra.</p>,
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
    target: ".vn-ai-fab",
    title: "Hỏi VietNotion",
    body: <p>Hỏi bằng tiếng Việt, trả lời có dẫn nguồn.</p>,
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
        Gõ <kbd>/</kbd> để chèn danh sách, bảng, sơ đồ…, <kbd>@</kbd> để nhắc tên ai đó.
      </p>
    ),
  },
  {
    target: ".vn-share-button",
    title: "Chia sẻ",
    body: <p>Mời người khác xem hoặc cùng sửa.</p>,
  },
  {
    target: 'button[aria-label="Lịch sử"]',
    title: "Lịch sử",
    body: <p>Xem và khôi phục bản cũ.</p>,
  },
];
