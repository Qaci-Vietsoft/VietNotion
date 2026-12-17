/**
 * Cửa duy nhất tới KaTeX.
 *
 * `import()` động nên KaTeX (và bảng kiểu của nó) thành một mảnh riêng, chỉ tải khi trang thật
 * sự có khối công thức. Phông chữ toán do chính máy chủ phục vụ: Vite chép các tệp phông mà
 * `katex.min.css` nhắc tới vào `assets/` cùng gói web, nên không có lời gọi nào ra CDN.
 * Tách riêng một module để bài kiểm thay được bằng bản giả, như `mermaidRenderer`.
 */

/** Dựng LaTeX thành HTML. Ném lỗi (thông điệp của KaTeX) khi công thức sai cú pháp. */
export async function renderMath(latex: string): Promise<string> {
  const [{ default: katex }] = await Promise.all([
    import("katex"),
    import("katex/dist/katex.min.css"),
  ]);
  return katex.renderToString(latex, {
    displayMode: true,
    throwOnError: true,
    // Công thức là chữ người dùng gõ: không cho nó chèn liên kết hay HTML tùy ý.
    trust: false,
    strict: "ignore",
    output: "htmlAndMathml",
  });
}
