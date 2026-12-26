---
name: VietNotion
description: Ghi chú tiếng Việt, trên máy tính và điện thoại
colors:
  page-bg: "#f5f5f7"
  surface: "#ffffff"
  hover: "#efeff2"
  border: "#e0e0e5"
  border-strong: "#cfcfd6"
  ink: "#1d1d1f"
  muted: "#626267"
  indigo: "#4338ca"
  on-indigo: "#ffffff"
  danger: "#dc2626"
  danger-bg: "#fdecec"
  band: "#1d1d1f"
  logo-slate: "#3F4655"
  logo-gold: "#FFD184"
  dark-page-bg: "#000000"
  dark-surface: "#1c1c1e"
  dark-ink: "#f5f5f7"
  dark-muted: "#a1a1a6"
  dark-indigo: "#5e5ce6"
  dark-accent: "#a5a4f7"
typography:
  display:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "clamp(2.25rem, 3.9vw, 3.25rem)"
    fontWeight: 800
    lineHeight: 1.1
    letterSpacing: "-0.02em"
  headline:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "clamp(1.625rem, 3vw, 2.25rem)"
    fontWeight: 800
    lineHeight: 1.15
  page-title:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "2.4rem"
    fontWeight: 700
    lineHeight: 1.2
  title:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "1.125rem"
    fontWeight: 700
    lineHeight: 1.35
  body:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "1rem"
    fontWeight: 400
    lineHeight: 1.6
  label:
    fontFamily: "Be Vietnam Pro, system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 500
    lineHeight: 1.4
rounded:
  sm: "8px"
  md: "12px"
  lg: "20px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "16px"
  lg: "24px"
  xl: "48px"
  section: "clamp(56px, 9vw, 112px)"
components:
  button-primary:
    backgroundColor: "{colors.indigo}"
    textColor: "{colors.on-indigo}"
    rounded: "{rounded.sm}"
    height: "48px"
    padding: "0 20px"
  button-outline:
    backgroundColor: "{colors.surface}"
    textColor: "{colors.ink}"
    rounded: "{rounded.sm}"
    height: "48px"
    padding: "0 20px"
  hero-paper:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
  auth-card:
    backgroundColor: "{colors.surface}"
    rounded: "{rounded.lg}"
    width: "min(440px, 100%)"
---

# VietNotion — hệ thiết kế

## Overview

VietNotion là sổ ghi chú tiếng Việt cho **mọi lứa tuổi**, dùng trên **máy tính và điện thoại** như nhau. Giao diện đi theo design system VietSoft (khung ứng dụng trong V-Launcher): nền xám rất nhạt, chữ gần đen, một màu nhấn duy nhất là chàm (indigo), font Be Vietnam Pro.

Tinh thần: **trang giấy trước, giao diện sau**. Ở trong app thì mọi thứ lùi lại để chữ của người dùng là thứ nổi nhất. Ở landing thì sản phẩm thật được đưa ra trước: hero là một ô viết thử dùng được ngay, ngay dưới là cùng một ghi chú chụp trên máy tính và điện thoại.

Không dùng: gradient, glassmorphism, chip nổi, mockup laptop vẽ tay, ảnh minh hoạ chung chung, emoji, dấu chấm than, lời chứng thực hay số liệu bịa.

## Colors

- **Chàm `indigo`** là màu nhấn duy nhất: nút chính, link, mục đang chọn, vòng focus. Không thêm màu nhấn thứ hai. Người dùng có thể tự chọn màu nhấn khác trong Cài đặt; mặc định vẫn là chàm.
- **Trung tính:** `page-bg` cho nền trang, `surface` cho ô nhập, thẻ, giấy; `border` cho đường kẻ mảnh, `border-strong` cho viền nút outline.
- **`band`** (#1d1d1f, tối) chỉ dùng cho đúng một dải trên landing: khối "Hai màn hình", để ảnh chụp app nổi lên.
- **Logo** dùng nguyên tệp chính thức (`web/public/icons/vietnotion.svg`, component `Logo`): sổ màu slate, dải đánh dấu vàng. Không vẽ lại, không đổi màu.
- **Chế độ tối:** nền đen, bề mặt #1c1c1e, chàm sáng hơn (`dark-indigo` cho nút, `dark-accent` cho chữ link) để giữ tương phản. Bóng đổ tắt hẳn.
- Độ tương phản đạt WCAG 2.2 AA; chữ phụ không nhạt hơn `muted`.

## Typography

- Một họ font: **Be Vietnam Pro** (có dấu tiếng Việt đầy đủ), dự phòng system-ui.
- Tiêu đề landing dùng weight 800 và chữ khít nhẹ (-0.02em); tiêu đề trang ghi chú weight 700.
- Không có chữ nào nhỏ hơn 13px. Thân văn 16px, dòng cao 1.6.
- `text-wrap: balance` cho tiêu đề, `pretty` cho đoạn văn.

## Layout

- Landing: khung tối đa 1216px, lề trong `clamp(16px, 4vw, 40px)`, khoảng cách giữa các section là `spacing.section`.
- Hero chia hai cột (chữ : ô viết thử ≈ 1 : 1.2); dưới 900px gom về một cột.
- Khối "Hai màn hình": ảnh máy tính co giãn, ảnh điện thoại cố định `clamp(200px, 22vw, 290px)`; dưới 720px xếp dọc, điện thoại lên trước.
- App: thanh bên trái + vùng viết; dưới 640px thanh bên thành ngăn kéo, đường dẫn trang chỉ giữ trang cha gần nhất.
- Vùng bấm tối thiểu 44px trên màn hình cảm ứng, 24px với chuột (cây trang).

## Elevation & Depth

Gần như phẳng. Có đúng một bóng đổ (`0 1px 2px rgb(0 0 0 / 4%), 0 8px 24px rgb(0 0 0 / 6%)`) cho giấy nổi và hộp thoại; phân tầng chủ yếu bằng nền (`page-bg` → `surface`) và đường kẻ mảnh. Ở chế độ tối không có bóng.

## Shapes

Ba mức bo góc: 8px (nút, ô nhập), 12px (thẻ nhỏ, menu), 20px (giấy hero, thẻ đăng nhập, ảnh chụp). Danh sách tính năng và mục "Dùng ở đâu" dùng đường kẻ ngang, không đóng khung thẻ.

## Components

- **Nút** (`.vn-btn`): cao 48px, chữ là động từ ("Viết thử ngay", "Đăng nhập"). Chính = nền chàm; outline = nền `surface`, viền `border-strong`, hover viền chàm.
- **Ô viết thử** (`HeroNote`): giấy trắng bo 20px, thanh trạng thái ("Trang thử, chưa lưu"), tiêu đề thẳng lề với thân văn (48px, 16px trên điện thoại), editor BlockNote thật. Chỉ lưu tạm vào tab khi người dùng đã sửa.
- **Thẻ đăng nhập** (`SignIn`): logo 48px, tiêu đề, một dòng phụ thường (không đậm), form một cột.
- **Đường dẫn trang** (`.vn-crumb`): không gian / trang cha (nút) / trang hiện tại (`aria-current="page"`).
- **Link bỏ qua** (`SkipLink`): ẩn, hiện khi focus bằng bàn phím, đưa tới vùng nội dung chính.
- **Cây trang:** trang có con có nút mở/thu kèm `aria-expanded`; trang lá có biểu tượng tệp, không có nút giả.

## Do's and Don'ts

- Nên: đưa sản phẩm thật lên trước (ô viết thử, ảnh chụp app thật).
- Nên: viết như nói với người lớn bình thường: ngắn, cụ thể, không cường điệu.
- Nên: thử mọi thay đổi ở 1440, 768 và 390px, cả sáng lẫn tối.
- Không: thêm màu nhấn, gradient, bóng đổ thứ hai.
- Không: lưới thẻ icon cùng kích thước, chip nổi, hiệu ứng hiện dần khi cuộn.
- Không: nhắm riêng học sinh hay một nhóm tuổi trong câu chữ.
