import { useState } from "react";

import type { PageNode } from "../api";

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
  trash: Array<{ id: number; title: string }>;
  selected: number | null;
  onSelect: (page: number) => void;
  onCreateChild: (parent: number) => void;
  onCreateRoot: () => void;
  onCreateFromTemplate: () => void;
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

  return (
    <li>
      <div
        className={`vn-tree-row${props.selected === node.id ? " is-selected" : ""}`}
        style={{ paddingInlineStart: `${depth * 14 + 6}px` }}
        draggable
        onDragStart={(event) => {
          event.dataTransfer.setData("text/vietnotion-page", String(node.id));
          event.dataTransfer.effectAllowed = "move";
        }}
        onDragOver={(event) => event.preventDefault()}
        onDrop={(event) => {
          event.preventDefault();
          event.stopPropagation();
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
          {hasChildren ? (open ? "▾" : "▸") : "·"}
        </button>
        <button type="button" className="vn-tree-title" onClick={() => props.onSelect(node.id)}>
          {node.title}
        </button>
        <span className="vn-tree-actions">
          <button
            type="button"
            title="Thêm trang con"
            onClick={() => props.onCreateChild(node.id)}
          >
            ＋
          </button>
          <button type="button" title="Bỏ vào thùng rác" onClick={() => props.onTrash(node.id)}>
            🗑
          </button>
        </span>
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
        <button type="button" onClick={props.onCreateRoot}>
          Trang mới
        </button>
        <button type="button" onClick={props.onCreateFromTemplate}>
          Từ mẫu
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
