import { useState } from "react";

import type { PageNode } from "../api";
import { ChevronDown, ChevronRight, Database, Eye, Icon, MessageSquare, Plus, Trash2 } from "./icons";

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
  onCreateRoot: () => void;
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
        <button
          type="button"
          className="vn-twisty"
          aria-label={open ? "Thu gọn" : "Mở rộng"}
          onClick={() => setOpen(!open)}
          disabled={!hasChildren}
        >
          {hasChildren ? <Icon as={open ? ChevronDown : ChevronRight} size={14} /> : <span className="vn-twisty-dot" aria-hidden="true" />}
        </button>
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
  return (
    <nav className="vn-sidebar">
      <div className="vn-sidebar-head">
        <h2>Trang</h2>
        <button type="button" title="Trang mới" aria-label="Trang mới" onClick={props.onCreateRoot}>
          <Icon as={Plus} size={16} />
        </button>
      </div>
      <ul
        className="vn-tree"
        onDragOver={(event) => event.preventDefault()}
        onDrop={(event) => {
          const dragged = Number(event.dataTransfer.getData("text/vietnotion-page"));
          if (dragged) props.onMove(dragged, null);
        }}
      >
        {props.tree.map((node) => (
          <Row key={node.id} node={node} depth={0} props={props} />
        ))}
      </ul>
      <p className="vn-hint">Kéo một trang lên trang khác để chuyển; thả vào vùng trống để đưa ra ngoài cùng.</p>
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
                <span>{page.title}</span>
                <button type="button" onClick={() => props.onRestore(page.id)}>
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
