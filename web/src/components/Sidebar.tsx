import { useState } from "react";

import type { PageNode } from "../api";
import { ChevronDown, ChevronRight, Database, Eye, FileText, Icon, MessageSquare, Plus, Trash2 } from "./icons";

export interface TreeNode extends PageNode {
  children: TreeNode[];
}

/** Dựng cây từ danh sách phẳng `{id, parent_id}` mà máy chủ trả về. */
export function buildTree(pages: PageNode[], rootIds: number[]): TreeNode[] {
  const nodes = new Map<number, TreeNode>();
  for (const page of pages) nodes.set(page.id, { ...page, children: [] });
  for (const node of nodes.values()) {
    if (node.parent_id !== null && nodes.has(node.parent_id) && !rootIds.includes(node.id)) {
      nodes.get(node.parent_id)!.children.push(node);
    }
  }
  return rootIds.map((id) => nodes.get(id)).filter((node): node is TreeNode => Boolean(node));
}

interface SidebarProps {
  tree: TreeNode[];
  /** "Được chia sẻ với tôi": trang xem được nhưng cây chính không với tới. */
  shared?: TreeNode[];
  trash: Array<{ id: number; title: string }>;
  selected: number | null;
  onSelect: (page: number) => void;
  onCreateChild: (parent: number) => void;
  /** Tạo trang ngoài cùng; `isPrivate` cho mục "Riêng tư". Không có thì không hiện nút (khách). */
  onCreateRoot?: (isPrivate?: boolean) => void;
  /** Tên không gian, cho nhãn mục "Không gian chung". */
  workspaceName?: string;
  onTrash: (page: number) => void;
  onRestore: (page: number) => void;
  onMove: (page: number, parent: number | null) => void;
}

function Row({
  node,
  depth,
  props,
}: {
  node: TreeNode;
  depth: number;
  props: SidebarProps;
}) {
  const [open, setOpen] = useState(true);
  const hasChildren = node.children.length > 0;
  // Thêm trang con, chuyển, bỏ vào thùng rác đều cần quyền sửa (máy chủ cũng chặn); không hiện
  // nút mà bấm vào chỉ để nhận lỗi 403. Thiếu `role` (máy chủ cũ) thì giữ hành vi cũ.
  const canEdit = node.role === undefined || node.role === "editor" || node.role === "owner";

  return (
    <li>
      <div
        className={`vn-tree-row${props.selected === node.id ? " is-selected" : ""}`}
        style={{ paddingInlineStart: `${depth * 14 + 6}px` }}
        draggable={canEdit}
        onDragStart={(event) => {
          event.dataTransfer.setData("text/vietnotion-page", String(node.id));
          event.dataTransfer.effectAllowed = "move";
        }}
        onDragOver={(event) => canEdit && event.preventDefault()}
        onDrop={(event) => {
          // Luôn chặn nổi bọt: thả lên trang chỉ xem mà để lọt ra vùng ngoài sẽ thành "đưa ra
          // ngoài cùng" — một thao tác người dùng không hề định làm.
          event.preventDefault();
          event.stopPropagation();
          if (!canEdit) return;
          const dragged = Number(event.dataTransfer.getData("text/vietnotion-page"));
          if (dragged && dragged !== node.id) props.onMove(dragged, node.id);
        }}
      >
        {/* Trang không có trang con: chỉ là biểu tượng, không phải nút (trình đọc màn hình khỏi đọc "Thu gọn, mờ"). */}
        {hasChildren ? (
          <button
            type="button"
            className="vn-twisty"
            aria-label={open ? `Thu gọn ${node.title}` : `Mở rộng ${node.title}`}
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            <Icon as={open ? ChevronDown : ChevronRight} size={14} />
          </button>
        ) : (
          <span className="vn-twisty is-leaf" aria-hidden="true">
            <Icon as={FileText} size={15} className="vn-leaf-icon" />
          </span>
        )}
        <button type="button" className="vn-tree-title" onClick={() => props.onSelect(node.id)}>
          {node.is_database ? <span className="vn-db-mark" role="img" aria-label="Bảng dữ liệu"><Icon as={Database} size={14} /> </span> : null}
          {node.title}
        </button>
        {canEdit ? (
          <span className="vn-tree-actions">
            <button
              type="button"
              title="Thêm trang con"
              aria-label="Thêm trang con"
              onClick={() => props.onCreateChild(node.id)}
            >
              <Icon as={Plus} size={14} />
            </button>
            <button type="button" title="Bỏ vào thùng rác" aria-label="Bỏ vào thùng rác" onClick={() => props.onTrash(node.id)}>
              <Icon as={Trash2} size={14} />
            </button>
          </span>
        ) : (
          <span
            className="vn-tree-role"
            role="img"
            title={node.role === "commenter" ? "Bạn có quyền bình luận trang này" : "Bạn chỉ có quyền xem trang này"}
            aria-label={node.role === "commenter" ? "Bình luận" : "Chỉ xem"}
          >
            <Icon as={node.role === "commenter" ? MessageSquare : Eye} size={14} />
          </span>
        )}
      </div>
      {open && hasChildren ? (
        <ul>
          {node.children.map((child) => (
            <Row key={child.id} node={child} depth={depth + 1} props={props} />
          ))}
        </ul>
      ) : null}
    </li>
  );
}

export function Sidebar(props: SidebarProps) {
  // Trang ngoài cùng chia hai mục: của riêng mình (đứng trước, vì trang mới mặc định riêng tư) và
  // mở cho cả nhóm.
  const common = props.tree.filter((node) => node.shared_with_workspace !== false);
  const personal = props.tree.filter((node) => node.shared_with_workspace === false);
  const dropToRoot = {
    onDragOver: (event: React.DragEvent) => event.preventDefault(),
    onDrop: (event: React.DragEvent) => {
      const dragged = Number(event.dataTransfer.getData("text/vietnotion-page"));
      if (dragged) props.onMove(dragged, null);
    },
  };
  return (
    <nav className="vn-sidebar">
      {props.onCreateRoot || personal.length ? (
        <section aria-label="Của tôi">
          <div className="vn-sidebar-head">
            <h2 title="Chỉ bạn thấy, trừ khi bạn chia sẻ">Của tôi</h2>
            {props.onCreateRoot ? (
              <button
                type="button"
                title="Trang mới của tôi"
                aria-label="Trang mới của tôi"
                onClick={() => props.onCreateRoot?.(true)}
              >
                <Icon as={Plus} size={16} />
              </button>
            ) : null}
          </div>
          <ul className="vn-tree" {...dropToRoot}>
            {personal.map((node) => (
              <Row key={node.id} node={node} depth={0} props={props} />
            ))}
          </ul>
          {personal.length === 0 ? <p className="vn-hint">Trang chỉ mình bạn thấy sẽ nằm ở đây.</p> : null}
        </section>
      ) : null}
      <section aria-label="Cả nhóm">
        <div className="vn-sidebar-head">
          <h2 title={props.workspaceName ? `Mọi thành viên “${props.workspaceName}” thấy và sửa được` : "Mọi thành viên thấy và sửa được"}>
            Cả nhóm
          </h2>
          {props.onCreateRoot ? (
            <button
              type="button"
              title="Trang mới cho cả nhóm"
              aria-label="Trang mới cho cả nhóm"
              onClick={() => props.onCreateRoot?.(false)}
            >
              <Icon as={Plus} size={16} />
            </button>
          ) : null}
        </div>
        <ul className="vn-tree" {...dropToRoot}>
          {common.map((node) => (
            <Row key={node.id} node={node} depth={0} props={props} />
          ))}
        </ul>
        {common.length === 0 ? <p className="vn-hint">Trang cả nhóm cùng xem sẽ nằm ở đây.</p> : null}
      </section>
      {props.shared?.length ? (
        <section className="vn-shared" aria-label="Được chia sẻ với tôi">
          <h3>Được chia sẻ với tôi</h3>
          <ul className="vn-tree">
            {props.shared.map((node) => (
              <Row key={node.id} node={node} depth={0} props={props} />
            ))}
          </ul>
        </section>
      ) : null}
      {props.trash.length ? (
        <section className="vn-trash">
          <h3>Thùng rác</h3>
          <ul>
            {props.trash.map((page) => (
              <li key={page.id}>
                <span title={page.title}>{page.title}</span>
                <button type="button" aria-label={`Khôi phục “${page.title}”`} onClick={() => props.onRestore(page.id)}>
                  Khôi phục
                </button>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </nav>
  );
}
