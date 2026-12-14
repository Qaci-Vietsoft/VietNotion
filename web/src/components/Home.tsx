import { useState } from "react";
import type { PageNode } from "../api";
import { ArrowDownToLine, FileText, Icon, LayoutTemplate, PenLine, Sparkles } from "./icons";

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
  workspaceName,
  pages,
  onOpen,
  onNewPage,
  onTemplates,
  onAsk,
  onExport,
}: {
  name: string | null;
  workspaceName: string;
  pages: HomePage[];
  onOpen: (page: number) => void;
  onNewPage: () => void;
  onTemplates: () => void;
  onAsk: () => void;
  /** Xuất cả không gian ra tệp nén; trả câu báo kết quả để hiện ngay dưới nút. */
  onExport?: () => Promise<string>;
}) {
  const [exporting, setExporting] = useState(false);
  const [exported, setExported] = useState<string | null>(null);
  return (
    <div className="vn-home">
      <h1>
        {greeting()}
        {name ? `, ${name}` : ""}
      </h1>
      <p>Không gian “{workspaceName}” · {pages.length} trang bạn xem được</p>

      <div className="vn-quick">
        <button type="button" onClick={onNewPage}>
          <span className="vn-quick-icon"><Icon as={PenLine} size={18} /></span>
          <strong>Trang mới</strong>
          <span>Bắt đầu từ một trang trống</span>
        </button>
        <button type="button" onClick={onTemplates}>
          <span className="vn-quick-icon"><Icon as={LayoutTemplate} size={18} /></span>
          <strong>Thư viện mẫu</strong>
          <span>Biên bản họp, kế hoạch, onboarding…</span>
        </button>
        <button type="button" onClick={onAsk}>
          <span className="vn-quick-icon is-ai"><Icon as={Sparkles} size={18} /></span>
          <strong>Hỏi VietNotion</strong>
          <span>Hỏi đáp trên tài liệu, có dẫn nguồn</span>
        </button>
        {onExport ? (
          <button
            type="button"
            disabled={exporting}
            onClick={() => {
              setExporting(true);
              setExported(null);
              onExport()
                .then(setExported)
                .catch((reason: Error) => setExported(reason.message))
                .finally(() => setExporting(false));
            }}
          >
            <span className="vn-quick-icon"><Icon as={ArrowDownToLine} size={18} /></span>
            <strong>{exporting ? "Đang xuất…" : "Xuất toàn bộ"}</strong>
            <span>Tệp .zip Markdown kèm tệp đính kèm, chỉ phần bạn xem được</span>
          </button>
        ) : null}
      </div>
      {exported ? <p className="vn-hint" role="status">{exported}</p> : null}

      <section className="vn-library" aria-label="Thư viện trang">
        <h2>Thư viện</h2>
        {pages.length === 0 ? (
          <p className="vn-hint">Chưa có trang nào. Bấm “Trang mới” hoặc chọn một mẫu để bắt đầu.</p>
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
