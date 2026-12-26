/**
 * "Bỏ qua tới nội dung" cho người dùng bàn phím: phím Tab đầu tiên dừng ở đây, Enter nhảy qua
 * thanh bên/thanh trên. Địa chỉ `#…` đang dùng để chọn màn hình, nên không đổi hash mà tự đưa
 * tiêu điểm tới vùng nội dung.
 */
export function SkipLink({ target }: { target: string }) {
  return (
    <a
      className="vn-skip"
      href={`#${target}`}
      onClick={(event) => {
        event.preventDefault();
        const node = document.getElementById(target);
        if (!node) return;
        if (!node.hasAttribute("tabindex")) node.setAttribute("tabindex", "-1");
        node.focus();
      }}
    >
      Bỏ qua tới nội dung
    </a>
  );
}
