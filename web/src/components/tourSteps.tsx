import type { TourStep } from "./Tour";

/**
 * Nội dung hai tour hướng dẫn. Bộ chọn trỏ vào lớp CSS hoặc nhãn đang có trong giao diện;
 * đổi tên lớp hay nhãn thì sửa ở đây, nếu không bước đó sẽ tự bị bỏ qua.
 */

/** Tour vỏ ứng dụng: mở lần đầu ở Trang chủ. */
export const APP_TOUR: TourStep[] = [
  {
    title: "Chào mừng tới VietNotion",
    body: (
      <p>
        Vài bước ngắn để làm quen. Bấm <b>Tiếp</b> hoặc phím <kbd>→</kbd>; bấm <b>Đóng</b> để bỏ qua, mở lại bất cứ lúc
        nào bằng nút <b>Hướng dẫn</b> ở chân thanh bên.
      </p>
    ),
  },
  {
    target: 'select[aria-label="Không gian làm việc"]',
    title: "Không gian làm việc",
    body: (
      <p>
        Mỗi <b>không gian</b> có trang, thành viên và quyền riêng. Chọn ở đây để chuyển giữa nhóm của bạn và các nhóm đã
        mời bạn.
      </p>
    ),
  },
  {
    target: ".vn-search",
    title: "Tìm kiếm",
    body: (
      <p>
        Gõ <b>không dấu</b> vẫn ra: “quy trinh nghi phep” tìm thấy “Quy trình nghỉ phép”. Bấm kết quả để nhảy thẳng tới
        đoạn khớp.
      </p>
    ),
  },
  {
    target: ".vn-nav",
    title: "Lối tắt",
    body: (
      <p>
        <b>Trang mới</b>, <b>Thư viện mẫu</b> (45 mẫu tiếng Việt), <b>Thông báo</b> khi ai đó nhắc bạn, <b>Thành viên</b>{" "}
        để mời người vào, <b>Tích hợp</b> cho token API, web clipper và webhook.
      </p>
    ),
  },
  {
    target: ".vn-side-scroll",
    title: "Cây trang",
    body: (
      <p>
        <b>Không gian chung</b>: cả nhóm thấy. <b>Riêng tư</b>: chỉ bạn thấy. Bấm <b>+</b> để thêm trang, kéo thả để
        chuyển trang. Trang đã xoá nằm ở <b>Thùng rác</b>, khôi phục được.
      </p>
    ),
  },
  {
    target: ".vn-quick",
    title: "Bắt đầu nhanh",
    body: (
      <p>
        Tạo trang trống, chọn mẫu, hỏi AI, hoặc <b>xuất toàn bộ</b> không gian ra tệp .zip Markdown. Dữ liệu luôn mang đi
        được.
      </p>
    ),
  },
  {
    target: ".vn-ai-fab",
    title: "Hỏi VietNotion",
    body: (
      <p>
        Hỏi bằng tiếng Việt, trả lời kèm số <b>[1]</b>, <b>[2]</b> dẫn về đúng trang. Tên, CCCD, số điện thoại được che
        trước khi gửi cho mô hình.
      </p>
    ),
  },
  {
    target: ".vn-theme-button",
    title: "Giao diện",
    body: (
      <p>
        Chọn <b>sáng</b>, <b>tối</b> hoặc theo máy, và một trong sáu màu nhấn.
      </p>
    ),
  },
  {
    target: ".vn-tour-button",
    title: "Xem lại hướng dẫn",
    body: (
      <p>
        Bấm đây để xem lại tour này. Khi đang mở một trang, nút này hướng dẫn phần soạn thảo, chia sẻ và lịch sử.
      </p>
    ),
  },
];

/** Tour trang: mở lần đầu người dùng mở một trang. */
export const PAGE_TOUR: TourStep[] = [
  {
    target: '[aria-label="Tiêu đề trang"]',
    title: "Tiêu đề",
    body: <p>Đặt tên trang ngay tại đây. Tên mới hiện luôn ở thanh bên.</p>,
  },
  {
    target: ".vn-editor-wrap",
    title: "Gõ / để chèn khối",
    body: (
      <p>
        Ở đầu dòng trống, gõ <kbd>/</kbd> rồi vài chữ: tiêu đề, danh sách, việc cần làm, <b>bảng dữ liệu</b>, công thức,
        sơ đồ, bảng vẽ tay. Gõ <kbd>@</kbd> để nhắc tên một người.
      </p>
    ),
  },
  {
    target: ".vn-save-state",
    title: "Tự lưu",
    body: (
      <p>
        Mọi thay đổi tự lưu. Mất mạng thì chữ được giữ trên máy và tự đồng bộ khi có mạng lại. Nhiều người sửa cùng lúc
        vẫn không mất chữ của nhau.
      </p>
    ),
  },
  {
    target: 'button[title="Nhận xét"]',
    title: "Nhận xét",
    body: <p>Đặt con trỏ vào một khối rồi mở khung nhận xét: nhận xét gắn vào khối đó. Gọi tên bằng @, người được nhắc nhận thông báo.</p>,
  },
  {
    target: ".vn-share-button",
    title: "Chia sẻ",
    body: (
      <p>
        Bốn mức quyền: <b>Chỉ xem</b>, <b>Bình luận</b>, <b>Chỉnh sửa</b>, <b>Toàn quyền</b>. Trang con theo quyền trang
        cha. Ở đây cũng xuất bản ra web, có mật khẩu và hạn dùng.
      </p>
    ),
  },
  {
    target: 'button[aria-label="Lịch sử"]',
    title: "Lịch sử phiên bản",
    body: <p>Xem các bản cũ, ai sửa gì, và quay lại một bản trước.</p>,
  },
  {
    target: 'button[aria-label="Thêm thao tác"]',
    title: "Thêm thao tác",
    body: (
      <p>
        <b>Trợ lý AI</b> viết tiếp, tóm tắt, dịch; nhập tệp Word, Markdown, CSV; tạo bảng dữ liệu con; gửi duyệt; xuất
        Markdown, HTML, PDF.
      </p>
    ),
  },
];
