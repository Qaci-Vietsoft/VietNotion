/**
 * Chuẩn hóa tiếng Việt cho việc so khớp: bỏ dấu, đổi `đ` thành `d`, hạ chữ thường.
 *
 * Dùng cho bộ lọc lệnh gạch chéo, nên người gõ không dấu ("tieu") vẫn tìm ra lệnh có dấu
 * ("Tiêu đề"). Giữ đúng một cách bỏ dấu với `tools/scenario-coverage/check.py` phía Python
 * và `vn-text` phía Rust: `đ`/`Đ` phải map tay vì không có phân rã NFD.
 */
export function stripDiacritics(text: string): string {
  return text
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .normalize("NFC");
}

/** Dạng so khớp: không dấu, chữ thường, khoảng trắng gom lại. */
export function foldForMatch(text: string): string {
  return stripDiacritics(text).toLowerCase().replace(/\s+/g, " ").trim();
}

/**
 * Khớp truy vấn với một nhãn lệnh. Khớp theo tiền tố của cả nhãn hoặc của bất kỳ từ nào trong
 * nhãn, cộng thêm các từ khóa phụ. Truy vấn rỗng khớp mọi lệnh.
 */
export function matchesQuery(
  query: string,
  label: string,
  keywords: readonly string[] = [],
): boolean {
  const needle = foldForMatch(query);
  if (needle === "") return true;
  const haystacks = [label, ...keywords].map(foldForMatch);
  return haystacks.some(
    (hay) => hay.startsWith(needle) || hay.split(" ").some((word) => word.startsWith(needle)),
  );
}
