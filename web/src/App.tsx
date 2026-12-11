import { useCallback, useEffect, useState } from "react";

import { api, storedToken, storeToken, type PageNode, type Workspace } from "./api";
import { PageEditor } from "./components/PageEditor";
import { SearchBox } from "./components/SearchBox";
import { Sidebar, buildTree, type TreeNode } from "./components/Sidebar";
import { SignIn } from "./components/SignIn";
import { TemplatePicker } from "./components/TemplatePicker";
import { loadDiagramSettings } from "./editor/diagramRuntime";

/**
 * Vỏ ứng dụng: đăng nhập, chọn không gian làm việc, cây trang, trình soạn thảo và tìm kiếm.
 *
 * Máy chủ không có đường "liệt kê mọi trang", chỉ có `GET /api/pages/:page/tree` cho một cây
 * con, nên cây bên trái được dựng từ danh sách trang ngoài cùng rồi lấy từng cây con.
 */
/** Cây trang thành danh sách phẳng, để các màn hình phụ chọn một trang bất kỳ. */
function flatten(nodes: TreeNode[]): Array<{ id: number; title: string }> {
  return nodes.flatMap((node) => [
    { id: node.id, title: node.title },
    ...flatten(node.children),
  ]);
}

export function App() {
  const [token, setToken] = useState<string | null>(storedToken());
  const [workspaces, setWorkspaces] = useState<Workspace[] | null>(null);
  const [workspace, setWorkspace] = useState<number | null>(null);
  const [picking, setPicking] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [tree, setTree] = useState<TreeNode[]>([]);
  const [trash, setTrash] = useState<Array<{ id: number; title: string }>>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Phiên còn hạn không? Token hết hạn thì quay về trang đăng nhập.
  useEffect(() => {
    if (!token) return;
    api.me(token).catch(() => {
      storeToken(null);
      setToken(null);
    });
  }, [token]);

  useEffect(() => {
    if (!token) {
      setWorkspaces(null);
      return;
    }
    api
      .workspaces()
      .then((list) => {
        setWorkspaces(list);
        setWorkspace((current) => current ?? list[0]?.id ?? null);
      })
      .catch((reason: Error) => setError(reason.message));
  }, [token]);

  const reload = useCallback(async () => {
    if (workspace === null) return;
    try {
      const roots = await api.rootPages(workspace);
      const subtrees = await Promise.all(roots.map((root) => api.subtree(root.id)));
      const pages: PageNode[] = subtrees.flat();
      setTree(buildTree(pages, roots.map((root) => root.id)));
      setTrash(await api.trashedPages(workspace));
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Không đọc được cây trang");
    }
  }, [workspace]);

  // Không gian nào tắt PlantUML thì lệnh chèn PlantUML không hiện trong danh sách gạch chéo.
  useEffect(() => {
    if (workspace === null) return;
    void loadDiagramSettings(workspace);
  }, [workspace]);

  useEffect(() => {
    void reload();
  }, [reload]);

  function guard<T>(work: Promise<T>) {
    work
      .then(() => reload())
      .catch((reason: Error) => setError(reason.message));
  }

  if (!token) return <SignIn onSignedIn={setToken} />;

  if (workspaces !== null && workspaces.length === 0) {
    return (
      <main className="vn-signin">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            const name = new FormData(event.currentTarget).get("name");
            if (typeof name !== "string" || name.trim() === "") return;
            api
              .createWorkspace(name.trim())
              .then((created) => {
                setWorkspaces([created]);
                setWorkspace(created.id);
              })
              .catch((reason: Error) => setError(reason.message));
          }}
        >
          <h1>Không gian làm việc đầu tiên</h1>
          <label htmlFor="name">Tên không gian</label>
          <input id="name" name="name" defaultValue="Không gian của tôi" required />
          <button type="submit">Tạo</button>
          {error ? <p className="vn-error">{error}</p> : null}
        </form>
      </main>
    );
  }

  const selectedTitle = (function find(nodes: TreeNode[]): string | null {
    for (const node of nodes) {
      if (node.id === selected) return node.title;
      const inside = find(node.children);
      if (inside) return inside;
    }
    return null;
  })(tree);

  return (
    <div className="vn-app">
      <header className="vn-top">
        <strong>VietNotion</strong>
        <select
          value={workspace ?? ""}
          onChange={(event) => {
            setWorkspace(Number(event.target.value));
            setSelected(null);
          }}
        >
          {(workspaces ?? []).map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
            </option>
          ))}
        </select>
        {workspace !== null ? (
          <SearchBox workspace={workspace} onOpen={setSelected} />
        ) : null}
        <button
          type="button"
          onClick={() => {
            void api.logout().catch(() => undefined);
            storeToken(null);
            setToken(null);
          }}
        >
          Thoát
        </button>
      </header>
      {error ? (
        <p className="vn-error vn-error-bar" role="alert">
          <span>{error}</span>
          <button type="button" onClick={() => void reload()}>
            Thử lại
          </button>
        </p>
      ) : null}
      {notice ? (
        <p className="vn-notice" role="status">
          <span>{notice}</span>
          <button type="button" onClick={() => setNotice(null)}>
            Đóng
          </button>
        </p>
      ) : null}
      {picking && workspace !== null ? (
        <TemplatePicker
          workspace={workspace}
          onClose={() => setPicking(false)}
          onCreated={(page, message) => {
            setPicking(false);
            setNotice(message);
            void reload().then(() => setSelected(page));
          }}
        />
      ) : null}
      <div className="vn-body">
        <Sidebar
          tree={tree}
          trash={trash}
          selected={selected}
          onSelect={setSelected}
          onCreateFromTemplate={() => setPicking(true)}
          onCreateRoot={() => {
            const title = window.prompt("Tên trang mới", "Trang không tên");
            if (!title || workspace === null) return;
            guard(api.createRootPage(workspace, title));
          }}
          onCreateChild={(parent) => {
            const title = window.prompt("Tên trang con", "Trang con");
            if (!title) return;
            guard(api.createChild(parent, title));
          }}
          onTrash={(page) => {
            if (!window.confirm("Bỏ trang này và cả cây con vào thùng rác?")) return;
            if (selected === page) setSelected(null);
            guard(api.trashPage(page));
          }}
          onRestore={(page) => guard(api.restorePage(page))}
          onMove={(page, parent) => guard(api.movePage(page, parent))}
        />
        <main className="vn-main">
          {selected !== null ? (
            <PageEditor
              key={selected}
              page={selected}
              title={selectedTitle ?? "Trang"}
              pages={flatten(tree)}
              onOpen={setSelected}
              onImported={() => void reload()}
            />
          ) : (
            <p className="vn-hint vn-empty">
              Chọn một trang bên trái, hoặc tạo trang mới. Trong trang, gõ <code>/</code> để mở
              danh sách lệnh.
            </p>
          )}
        </main>
      </div>
    </div>
  );
}
