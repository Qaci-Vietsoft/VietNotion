import { useCallback, useEffect, useState } from "react";

import { api, storedToken, storeToken, type AppNotification, type PageNode, type Workspace } from "./api";
import { ChatPanel } from "./components/ChatPanel";
import { Home, homePages } from "./components/Home";
import { MembersPanel } from "./components/MembersPanel";
import { PageEditor } from "./components/PageEditor";
import { SearchBox } from "./components/SearchBox";
import { Sidebar, buildTree, type TreeNode } from "./components/Sidebar";
import { SignIn } from "./components/SignIn";
import { TemplatePicker } from "./components/TemplatePicker";
import { firebaseSignOut } from "./firebase";
import { forgetAll } from "./offline";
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
  const [shared, setShared] = useState<TreeNode[]>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chat, setChat] = useState(false);
  const [inbox, setInbox] = useState<{ unread: number; items: AppNotification[] }>({ unread: 0, items: [] });
  const [bell, setBell] = useState(false);
  const [people, setPeople] = useState(false);
  const [offline, setOfflineBanner] = useState<number | null>(null);

  // Mất mạng: hiện băng "Đang ngoại tuyến" kèm giờ của bản đang xem; có mạng lại thì tự tắt
  // (lần gọi máy chủ kế tiếp thành công là đủ — không cần người dùng tải lại).
  useEffect(() => {
    const down = (event: Event) => setOfflineBanner((event as CustomEvent<{ since?: number }>).detail?.since ?? Date.now());
    const up = () => setOfflineBanner(null);
    window.addEventListener("vn-offline", down);
    window.addEventListener("vn-online", up);
    return () => {
      window.removeEventListener("vn-offline", down);
      window.removeEventListener("vn-online", up);
    };
  }, []);
  const [myId, setMyId] = useState<number | null>(null);
  const [focusComment, setFocusComment] = useState<number | null>(null);
  const [focusBlock, setFocusBlock] = useState<number | null>(null);
  const [myName, setMyName] = useState<string | null>(null);

  /**
   * Người dùng tự chuyển trang (cây, kết quả tìm kiếm, liên kết): thông báo cấp App của thao tác
   * trước — "đã tạo trang từ mẫu"… — không còn nói về trang đang xem nữa, nên bỏ đi. Luồng tạo
   * từ mẫu vẫn gọi thẳng `setSelected`, để thông báo vừa đặt không bị xoá ngay.
   */
  const openPage = useCallback((page: number) => {
    setNotice(null);
    setFocusComment(null);
    setFocusBlock(null);
    setSelected(page);
  }, []);

  const loadInbox = useCallback(() => {
    api
      .notifications()
      .then((result) => setInbox({ unread: result.unread, items: result.notifications }))
      .catch(() => undefined);
  }, []);

  // Chuông thông báo: đọc khi đăng nhập, rồi đọc lại mỗi 30 giây và mỗi khi quay lại tab.
  useEffect(() => {
    if (!token) return;
    loadInbox();
    const timer = window.setInterval(loadInbox, 30_000);
    window.addEventListener("focus", loadInbox);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", loadInbox);
    };
  }, [token, loadInbox]);

  /** Mở một thông báo: sang đúng không gian, mở trang, mở khung nhận xét tại đúng nhận xét. */
  function openNotification(item: AppNotification) {
    setBell(false);
    api
      .openNotification(item.id)
      .then((target) => {
        openPage(target.page_id);
        setFocusComment(target.comment_id);
        loadInbox();
      })
      .catch((reason: Error) => setError(reason.message));
  }

  /**
   * Xoá **mọi** trạng thái gắn với người đang đăng nhập, không chỉ token.
   *
   * Trước đây Thoát chỉ xoá token: người sau đăng nhập vào cùng không gian thì hiệu ứng tải cây
   * trang không chạy lại (số không gian không đổi), nên cây của người trước — kể cả tiêu đề những
   * trang người sau không có quyền — nằm nguyên trên màn hình. Trên máy dùng chung đó là lộ dữ liệu.
   */
  const signOut = useCallback(() => {
    void forgetAll();
    void firebaseSignOut().catch(() => undefined);
    storeToken(null);
    setToken(null);
    setWorkspaces(null);
    setWorkspace(null);
    setTree([]);
    setShared([]);
    setTrash([]);
    setSelected(null);
    setNotice(null);
    setError(null);
    setPicking(false);
    setChat(false);
    setMyName(null);
    setInbox({ unread: 0, items: [] });
    setBell(false);
    setPeople(false);
    setMyId(null);
  }, []);

  // Phiên còn hạn không? Token hết hạn thì quay về trang đăng nhập.
  useEffect(() => {
    if (!token) return;
    api.me(token).catch(signOut);
  }, [token, signOut]);

  useEffect(() => {
    if (!token) {
      setWorkspaces(null);
      return;
    }
    api
      .workspaces()
      .then((list) => {
        setWorkspaces(list);
        // Chỉ giữ không gian đang chọn nếu người này thật sự là thành viên của nó.
        setWorkspace((current) =>
          current !== null && list.some((item) => item.id === current)
            ? current
            : (list[0]?.id ?? null),
        );
      })
      .catch((reason: Error) => setError(reason.message));
  }, [token]);

  const reload = useCallback(async () => {
    if (workspace === null) return;
    try {
      const [allRoots, sharedRoots] = await Promise.all([api.rootPages(workspace), api.sharedPages(workspace)]);
      // Trang người khác chia sẻ cho mình chỉ hiện ở mục "Được chia sẻ với tôi", không lặp lại.
      const sharedIds = new Set(sharedRoots.map((root) => root.id));
      const roots = allRoots.filter((root) => !sharedIds.has(root.id));
      const subtrees = await Promise.all(roots.map((root) => api.subtree(root.id)));
      const pages: PageNode[] = subtrees.flat();
      setTree(buildTree(pages, roots.map((root) => root.id)));
      // Trang được chia sẻ riêng kèm cây con của nó (cây chính không với tới vì không xem được cha).
      const sharedTrees = await Promise.all(sharedRoots.map((root) => api.subtree(root.id)));
      setShared(buildTree(sharedTrees.flat(), sharedRoots.map((root) => root.id)));
      setTrash(await api.trashedPages(workspace));
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Không đọc được cây trang");
    }
  }, [workspace]);

  // Tên hiển thị ở chân thanh bên: máy chủ chỉ trả id của phiên, tên lấy từ danh sách thành viên.
  useEffect(() => {
    if (!token || workspace === null) return;
    let cancelled = false;
    Promise.all([api.me(), api.members(workspace)])
      .then(([self, members]) => {
        if (cancelled) return;
        setMyId(self.id);
        const subject = members.find((member) => member.id === self.id)?.subject ?? null;
        setMyName(subject?.replace(/^dev:/, "") ?? null);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [token, workspace]);

  // Không gian nào tắt PlantUML thì lệnh chèn PlantUML không hiện trong danh sách gạch chéo.
  useEffect(() => {
    if (workspace === null) return;
    void loadDiagramSettings(workspace);
  }, [workspace]);

  useEffect(() => {
    void reload();
  }, [reload]);

  /** Tạo trang "không tên" rồi mở ngay, như Notion — tiêu đề sửa trực tiếp trên trang. */
  function createAndOpen(work: Promise<{ id: number }>) {
    work
      .then(async (created) => {
        await reload();
        setNotice(null);
        setSelected(created.id);
      })
      .catch((reason: Error) => setError(reason.message));
  }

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

  const selectedNode = (function find(nodes: TreeNode[]): TreeNode | null {
    for (const node of nodes) {
      if (node.id === selected) return node;
      const inside = find(node.children);
      if (inside) return inside;
    }
    return null;
  })([...tree, ...shared]);
  const selectedTitle = selectedNode?.title ?? null;

  const workspaceName = workspaces?.find((item) => item.id === workspace)?.name ?? "";
  const newRootPage = () => {
    if (workspace === null) return;
    createAndOpen(api.createRootPage(workspace, "Trang không tên"));
  };

  return (
    <div className="vn-app">
      <aside className="vn-side" aria-label="Thanh bên">
        <div className="vn-side-top">
          <div className="vn-side-brand">
            <span className="vn-logo" aria-hidden="true">V</span>
            <select
              aria-label="Không gian làm việc"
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
          </div>
          {workspace !== null ? <SearchBox workspace={workspace} onOpen={openPage} /> : null}
        </div>
        <nav className="vn-nav" aria-label="Điều hướng">
          <button
            type="button"
            className="vn-nav-item"
            aria-current={selected === null ? "page" : undefined}
            onClick={() => {
              setNotice(null);
              setSelected(null);
            }}
          >
            <span className="vn-nav-icon">⌂</span>Trang chủ
          </button>
          <button type="button" className="vn-nav-item" onClick={newRootPage}>
            <span className="vn-nav-icon">✎</span>Trang mới
          </button>
          <button type="button" className="vn-nav-item" onClick={() => setPicking(true)}>
            <span className="vn-nav-icon">▦</span>Thư viện mẫu
          </button>
          <button
            type="button"
            className="vn-nav-item"
            aria-pressed={chat}
            onClick={() => setChat((open) => !open)}
          >
            <span className="vn-nav-icon is-ai">✦</span>Hỏi VietNotion
          </button>
          <button
            type="button"
            className="vn-nav-item"
            aria-expanded={bell}
            onClick={() => {
              setBell((open) => !open);
              loadInbox();
            }}
          >
            <span className="vn-nav-icon">🔔</span>Thông báo
            {inbox.unread ? <span className="vn-badge" aria-label={`${inbox.unread} chưa đọc`}>{inbox.unread}</span> : null}
          </button>
          {bell ? (
            <div className="vn-inbox" role="list" aria-label="Thông báo">
              {inbox.items.length === 0 ? <p className="vn-hint">Chưa có thông báo nào.</p> : null}
              {inbox.items.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  role="listitem"
                  className={item.read ? "" : "is-unread"}
                  onClick={() => openNotification(item)}
                >
                  <strong>{item.author ?? "Ai đó"}</strong> nhắc bạn trong <strong>{item.page_title}</strong>
                  {item.excerpt ? <span className="vn-hint">“{item.excerpt}”</span> : null}
                </button>
              ))}
            </div>
          ) : null}
          <button type="button" className="vn-nav-item" onClick={() => setPeople(true)}>
            <span className="vn-nav-icon">👥</span>Thành viên
          </button>
        </nav>
        <div className="vn-side-scroll">
          <Sidebar
            tree={tree}
            shared={shared}
            trash={trash}
            selected={selected}
            onSelect={openPage}
            onCreateRoot={newRootPage}
            onCreateChild={(parent) => createAndOpen(api.createChild(parent, "Trang không tên"))}
            onTrash={(page) => {
              if (!window.confirm("Bỏ trang này và cả cây con vào thùng rác?")) return;
              if (selected === page) setSelected(null);
              guard(api.trashPage(page));
            }}
            onRestore={(page) => guard(api.restorePage(page))}
            onMove={(page, parent) => guard(api.movePage(page, parent))}
          />
        </div>
        <div className="vn-side-foot">
          <span className="vn-avatar" aria-hidden="true">
            {(myName ?? "?").slice(0, 1).toUpperCase()}
          </span>
          <span className="vn-me">{myName ?? "…"}</span>
          <button
            type="button"
            onClick={() => {
              void api.logout().catch(() => undefined);
              signOut();
            }}
          >
            Thoát
          </button>
        </div>
      </aside>

      {people && workspace !== null ? (
        <MembersPanel
          workspace={workspace}
          workspaceName={workspaceName}
          isAdmin={workspaces?.find((item) => item.id === workspace)?.role === "admin"}
          me={myId}
          onClose={() => setPeople(false)}
        />
      ) : null}

      <main className="vn-main">
        {offline !== null ? (
          <p className="vn-banner vn-offline" role="status">
            <span>
              Mất kết nối tới máy chủ — bạn đang đọc bản lưu trên máy
              {` (lưu lúc ${new Date(offline).toLocaleTimeString("vi-VN", { hour: "2-digit", minute: "2-digit" })})`}. Tạm
              khoá sửa; kết nối lại được thì tự trở lại bình thường.
            </span>
            <button type="button" onClick={() => void reload()}>
              Thử lại
            </button>
          </p>
        ) : null}
        {error ? (
          <p className="vn-banner vn-error-bar" role="alert">
            <span>{error}</span>
            <button type="button" onClick={() => void reload()}>
              Thử lại
            </button>
          </p>
        ) : null}
        {notice ? (
          <p className="vn-banner vn-notice" role="status">
            <span>{notice}</span>
            <button type="button" onClick={() => setNotice(null)}>
              Đóng
            </button>
          </p>
        ) : null}
        {selected !== null && workspace !== null ? (
          <PageEditor
            key={`${selected}:${focusComment ?? ""}:${focusBlock ?? ""}`}
            focusComment={focusComment}
            focusBlock={focusBlock}
            page={selected}
            title={selectedTitle ?? "Trang"}
            workspace={workspace}
            workspaceName={workspaceName}
            pages={flatten([...tree, ...shared])}
            onOpen={openPage}
            onImported={() => void reload()}
            onRenamed={() => void reload()}
            isDatabase={selectedNode?.is_database ?? false}
            onCreatedChild={(page) => {
              void reload().then(() => openPage(page));
            }}
          />
        ) : workspace !== null ? (
          <Home
            name={myName}
            workspaceName={workspaceName}
            pages={homePages([...tree, ...shared])}
            onOpen={openPage}
            onNewPage={newRootPage}
            onTemplates={() => setPicking(true)}
            onAsk={() => setChat(true)}
            onExport={async () => {
              const { blob, excluded } = await api.exportWorkspace(workspace);
              const url = URL.createObjectURL(blob);
              const link = document.createElement("a");
              link.href = url;
              link.download = `${workspaceName || "vietnotion"}.zip`;
              link.click();
              setTimeout(() => URL.revokeObjectURL(url), 10_000);
              return excluded
                ? `Đã tải tệp nén. ${excluded} trang không có trong bản xuất vì bạn không có quyền xem.`
                : "Đã tải tệp nén cả không gian.";
            }}
          />
        ) : null}
      </main>

      {chat && workspace !== null ? (
        <ChatPanel
          workspace={workspace}
          workspaceName={workspaceName}
          page={selected}
          pageTitle={selectedTitle}
          onClose={() => setChat(false)}
          onOpen={(page, inWorkspace, block) => {
            if (inWorkspace !== workspace) setWorkspace(inWorkspace);
            openPage(page);
            setFocusBlock(block ?? null);
          }}
        />
      ) : (
        <button
          type="button"
          className="vn-ai-fab"
          aria-label="Hỏi VietNotion"
          title="Hỏi VietNotion"
          onClick={() => setChat(true)}
        >
          ✦
        </button>
      )}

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
    </div>
  );
}
