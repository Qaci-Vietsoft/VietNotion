/**
 * Cửa duy nhất tới Mermaid.
 *
 * Tách riêng vì hai lý do. Thứ nhất, `import()` động nên gói Mermaid thành một mảnh riêng,
 * chỉ tải khi trang thật sự có sơ đồ. Thứ hai, đây là chỗ bài kiểm thay được bằng một bản
 * giả — thay một module của mình thì chắc chắn, còn thay thẳng gói `mermaid` thì không:
 * `import("mermaid")` có lúc vẫn lấy về gói thật.
 */

/** Dựng một sơ đồ Mermaid thành SVG, ngay trên máy người dùng. */
export async function renderMermaid(id: string, source: string): Promise<string> {
  const mermaid = (await import("mermaid")).default;
  const dark = window.matchMedia?.("(prefers-color-scheme: dark)").matches ?? false;
  mermaid.initialize({
    startOnLoad: false,
    // Sơ đồ là chữ người dùng gõ, nên không cho nó chèn HTML hay chạy script.
    securityLevel: "strict",
    // Chủ đề sáng mặc định cho ra những ô trắng chói trên nền tối, lạc hẳn khỏi trang.
    theme: dark ? "dark" : "neutral",
    darkMode: dark,
    fontFamily: "inherit",
  });
  const { svg } = await mermaid.render(id, source);
  return svg;
}
