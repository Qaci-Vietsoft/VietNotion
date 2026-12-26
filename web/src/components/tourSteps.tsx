import type { TourStep } from "./Tour";

/**
 * Nội dung hai tour hướng dẫn, viết cho học sinh: mỗi bước một việc làm được ngay, lời lẽ đời
 * thường, không nói thuật ngữ. Bộ chọn trỏ vào lớp CSS hoặc nhãn đang có trong giao diện; đổi tên
 * lớp hay nhãn thì sửa ở đây, nếu không bước đó sẽ tự bị bỏ qua (ví dụ khi trợ lý AI chưa bật).
 */

/** Tour vỏ ứng dụng: mở lần đầu ở Trang chủ. */
export const APP_TOUR: TourStep[] = [
  {
    target: ".vn-quick",
    title: "Bắt đầu ghi bài",
    body: (
      <p>
        Bấm <b>Trang mới</b> để ghi bài, hoặc <b>Dùng mẫu có sẵn</b> như ghi chép môn học, kế hoạch ôn thi.
      </p>
    ),
  },
  {
    target: ".vn-side-scroll",
    title: "Trang của bạn",
    body: (
      <p>
        Trang mới nằm ở <b>Của tôi</b>, chỉ mình bạn thấy. Trang ở <b>Cả nhóm</b> thì mọi người trong nhóm cùng xem.
      </p>
    ),
  },
  {
    target: ".vn-search",
    title: "Quên để đâu?",
    body: <p>Gõ vào ô tìm, không cần gõ dấu. Bấm kết quả là nhảy tới đúng đoạn đó.</p>,
  },
  {
    target: ".vn-ai-fab",
    title: "Hỏi VietNotion",
    body: <p>Hỏi về chính ghi chú của bạn: tóm tắt bài, lập kế hoạch ôn. Câu trả lời ghi rõ lấy từ trang nào.</p>,
  },
  {
    target: ".vn-tour-button",
    title: "Xem lại hướng dẫn",
    body: <p>Bấm nút này bất cứ lúc nào.</p>,
  },
];

/** Tour trang: mở lần đầu người dùng mở một trang. */
export const PAGE_TOUR: TourStep[] = [
  {
    target: ".vn-title-input",
    title: "Đặt tên trước",
    body: <p>Gõ tên trang, ví dụ “Sinh học – Bài 5”. Tìm lại sẽ dễ hơn nhiều.</p>,
  },
  {
    target: ".vn-editor-wrap",
    title: "Gõ / để chèn",
    body: (
      <p>
        Gõ <kbd>/</kbd> để chèn danh sách, việc cần làm, bảng, hình ảnh, <b>công thức Toán</b> hoặc <b>bảng vẽ tay</b>.
      </p>
    ),
  },
  {
    target: ".vn-share-button",
    title: "Học nhóm",
    body: <p>Chia sẻ trang cho bạn cùng nhóm để cùng sửa, ai gõ gì cũng thấy ngay.</p>,
  },
  {
    target: 'button[aria-label="Lịch sử"]',
    title: "Lỡ xoá mất?",
    body: <p>Mở lịch sử để lấy lại bản cũ.</p>,
  },
];
