import type { PageNode } from "../api";
import { FileText, Icon, LayoutTemplate, PenLine, Sparkles, Upload } from "./icons";

/**
 * Trang chủ của một không gian: lời chào, vài lối tắt, và thư viện mọi trang đang xem được.
 *
 * Thay cho dòng chữ "Chọn một trang bên trái" — màn hình đầu tiên người dùng thấy nên cho họ
 * việc để làm ngay, như trang Home và Library của Notion.
 */

export interface HomePage {
  id: number;
  title: string;
  /** Đường dẫn các trang cha, để phân biệt hai trang trùng tên. */
  path: string;
}

function greeting(now = new Date()): string {
  const hour = now.getHours();
  return hour < 11 ? "Chào buổi sáng" : hour < 18 ? "Chào buổi chiều" : "Chào buổi tối";
}

export function Home({
  name,
  pages,
  onOpen,
  onNewPage,
  onTemplates,
  onAsk,
  onImport,
}: {
  /** Nhập tệp Word, Markdown, Notion, CSV; không có thì ẩn (khách). */
  onImport?: () => void;
  name: string | null;
  /** Giữ để tương thích chỗ gọi; Trang chủ không còn nhắc tên không gian. */
  workspaceName?: string;
  pages: HomePage[];
  onOpen: (page: number) => void;
  onNewPage: () => void;
  onTemplates: () => void;
  /** Không có khi trợ lý AI chưa được bật: khi đó không hiện thẻ Hỏi VietNotion. */
  onAsk?: () => void;
}) {
  return (
    <div className="vn-home">
      <h1>
        {greeting()}
        {name ? `, ${name}` : ""}
      </h1>
      <p>Hôm nay bạn muốn ghi gì?</p>

      <div className="vn-quick">
        <button type="button" className="is-primary" onClick={onNewPage}>
          <span className="vn-quick-icon"><Icon as={PenLine} size={18} /></span>
          <strong>Trang mới</strong>
          <span>Ghi bài, ghi chú, việc cần làm</span>
        </button>
        <button type="button" onClick={onTemplates}>
          <span className="vn-quick-icon"><Icon as={LayoutTemplate} size={18} /></span>
          <strong>Dùng mẫu có sẵn</strong>
          <span>Ghi chép môn học, kế hoạch ôn thi, thời gian biểu…</span>
        </button>
        {onImport ? (
          <button type="button" onClick={onImport}>
            <span className="vn-quick-icon"><Icon as={Upload} size={18} /></span>
            <strong>Nhập tệp</strong>
            <span>Mang bài Word, ghi chú Markdown, Notion vào đây</span>
          </button>
        ) : null}
        {onAsk ? (
          <button type="button" onClick={onAsk}>
            <span className="vn-quick-icon is-ai"><Icon as={Sparkles} size={18} /></span>
            <strong>Hỏi VietNotion</strong>
            <span>Hỏi về ghi chú của bạn, có chỉ rõ lấy từ trang nào</span>
          </button>
        ) : null}
      </div>

      <section className="vn-library" aria-label="Trang của bạn">
        <h2>Trang của bạn{pages.length ? <span className="vn-count"> · {pages.length}</span> : null}</h2>
        {pages.length === 0 ? (
          <p className="vn-hint">Chưa có trang nào. Bấm “Trang mới” để ghi bài đầu tiên, hoặc chọn một mẫu có sẵn.</p>
        ) : (
          <ul>
            {pages.map((page) => (
              <li key={page.id}>
                <button type="button" onClick={() => onOpen(page.id)}>
                  <Icon as={FileText} />
                  <span>{page.title}</span>
                  {page.path ? <span className="vn-path">{page.path}</span> : null}
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}

/** Dàn phẳng cây trang thành danh sách kèm đường dẫn cha. */
export function homePages(nodes: Array<PageNode & { children: unknown[] }>, path = ""): HomePage[] {
  return nodes.flatMap((node) => [
    { id: node.id, title: node.title, path },
    ...homePages(
      node.children as Array<PageNode & { children: unknown[] }>,
      path ? `${path} / ${node.title}` : node.title,
    ),
  ]);
}
