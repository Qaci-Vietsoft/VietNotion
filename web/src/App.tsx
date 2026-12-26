import { useCallback, useEffect, useRef, useState } from "react";

import { api, storedToken, storeToken, type AppNotification, type Invitation, type PageNode, type PendingApproval, type Workspace } from "./api";
import { ChatPanel } from "./components/ChatPanel";
import { linkedPage } from "./links";
import { ThemeButton } from "./components/ThemeButton";
import { importGuestNote, loadGuestNote } from "./guestNote";
import { Home, homePages } from "./components/Home";
import { AuditPanel } from "./components/AuditPanel";
import { BackupPanel } from "./components/BackupPanel";
import { IntegrationsPanel } from "./components/IntegrationsPanel";
import { Panel } from "./components/Panel";
import { MembersPanel } from "./components/MembersPanel";
import { PageEditor } from "./components/PageEditor";
import { ImportPanel } from "./components/ImportPanel";
import { SearchBox } from "./components/SearchBox";
import { Sidebar, buildTree, type TreeNode } from "./components/Sidebar";
import { SignedOut } from "./components/Landing";
import { TemplatePicker } from "./components/TemplatePicker";
import { InvitationsBanner } from "./components/InvitationsBanner";
import { markTourSeen, Tour, tourSeen, type TourName } from "./components/Tour";
import { APP_TOUR, PAGE_TOUR } from "./components/tourSteps";
import { firebaseSignOut } from "./firebase";
import { forgetAll } from "./offline";
import { startBackgroundSync } from "./offlineSync";
import { loadDiagramSettings } from "./editor/diagramRuntime";
import { Archive, ArrowDownToLine, Bell, ChevronDown, CircleHelp, House, Icon, LayoutTemplate, Menu, PenLine, Plug, ScrollText, Settings, Sparkles, Stamp, Upload, Users, Zap } from "./components/icons";
import { useAiAvailable } from "./components/modelStatus";
import { AiSettingsDialog } from "./components/AiSettingsDialog";
import { SkipLink } from "./components/SkipLink";
import { Logo } from "./components/Logo";

/**
 * Vỏ ứng dụng: đăng nhập, chọn không gian làm việc, cây trang, trình soạn thảo và tìm kiếm.
 *
 * Máy chủ không có đường "liệt kê mọi trang", chỉ có `GET /api/pages/:page/tree` cho một cây
 * con, nên cây bên trái được dựng từ danh sách trang ngoài cùng rồi lấy từng cây con.
 */
/** Cây trang thành danh sách phẳng, để các màn hình phụ chọn một trang bất kỳ. */
function flatten(nodes: TreeNode[]): Array<{ id: number; title: string; is_database?: boolean }> {
  return nodes.flatMap((node) => [
    { id: node.id, title: node.title, is_database: node.is_database },
    ...flatten(node.children),
  ]);
}

/** Các trang cha của `id`, từ ngoài vào trong (không gồm chính nó); không thấy thì rỗng. */
export function trailOf(nodes: TreeNode[], id: number): Array<{ id: number; title: string }> {
  for (const node of nodes) {
    if (node.id === id) return [];
    const inside = trailOf(node.children, id);
    if (inside.length > 0 || findNode(node.children, id)) return [{ id: node.id, title: node.title }, ...inside];
  }
  return [];
}

/** Tìm một trang trong cây (kể cả cây được chia sẻ) để biết trang cha cũ trước khi chuyển. */
function findNode(nodes: TreeNode[], id: number): TreeNode | null {
  for (const node of nodes) {
    if (node.id === id) return node;
    const inside = findNode(node.children, id);
    if (inside) return inside;
  }
  return null;
}

export function App() {
  const [token, setToken] = useState<string | null>(storedToken());
  const [workspaces, setWorkspaces] = useState<Workspace[] | null>(null);
  const [workspace, setWorkspace] = useState<number | null>(null);
  const [picking, setPicking] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  /** Lần chuyển trang gần nhất, để bấm Hoàn tác đưa trang về trang cha cũ. */
  const [moved, setMoved] = useState<{ page: number; title: string; from: number | null } | null>(null);
  const [tree, setTree] = useState<TreeNode[]>([]);
  const [trash, setTrash] = useState<Array<{ id: number; title: string }>>([]);
  const [shared, setShared] = useState<TreeNode[]>([]);
  const [selected, setSelected] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [chat, setChat] = useState(false);
  // Trợ lý AI chưa được cấu hình thì ẩn mọi lối vào AI (không ai phải gặp lỗi "chưa cấu hình").
  const aiAvailable = useAiAvailable() === true;
  // Nhóm "Cài đặt" ở thanh bên: Thành viên, Tích hợp, Nhật ký, Sao lưu, tải ghi chú về máy.
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aiSettings, setAiSettings] = useState(false);
  // Nhập tệp từ Trang chủ/thanh bên (không cần mở trang nào trước).
  const [importingFile, setImportingFile] = useState(false);
  // Trang vừa tạo: mở ra là chọn sẵn ô tiêu đề để gõ tên ngay.
  const [freshPage, setFreshPage] = useState<number | null>(null);
  const [inbox, setInbox] = useState<{ unread: number; items: AppNotification[] }>({ unread: 0, items: [] });
  const [bell, setBell] = useState(false);
  const [people, setPeople] = useState(false);
  const [auditing, setAuditing] = useState(false);
  const [backingUp, setBackingUp] = useState(false);
  const [integrating, setIntegrating] = useState(false);
  // Yêu cầu duyệt đang chờ tôi (mọi không gian), đọc cùng nhịp với chuông thông báo.
  const [reviews, setReviews] = useState<PendingApproval[]>([]);
  const [reviewList, setReviewList] = useState(false);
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
  // Tour hướng dẫn: tự mở một lần (vỏ ứng dụng ở Trang chủ, rồi phần trang khi mở trang đầu tiên),
  // xem lại bằng nút Hướng dẫn ở chân thanh bên.
  const [tour, setTour] = useState<TourName | null>(null);
  const tourRef = useRef<TourName | null>(null);
  tourRef.current = tour;
  const closeTour = useCallback(() => {
    if (tourRef.current) markTourSeen(tourRef.current);
    setTour(null);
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
  // Thanh bên dạng ngăn kéo trên màn hẹp (điện thoại): mở bằng nút ☰, tự đóng khi đổi trang.
  const [navOpen, setNavOpen] = useState(false);
  useEffect(() => {
    if (!navOpen) return;
    const close = (event: KeyboardEvent) => event.key === "Escape" && setNavOpen(false);
    window.addEventListener("keydown", close);
    return () => window.removeEventListener("keydown", close);
  }, [navOpen]);

  useEffect(() => setNavOpen(false), [selected]);

  const openPage = useCallback((page: number) => {
    setNavOpen(false);
    setNotice(null);
    setFocusComment(null);
    setFocusBlock(null);
    setFreshPage(null);
    setSelected(page);
  }, []);

  // Liên kết tới trang (`#/p/<id>`): mở khi vào app (kể cả sau khi đăng nhập) hoặc khi dán vào
  // thanh địa chỉ của tab đang mở. Trang ở không gian khác thì chuyển sang không gian đó.
  const [link, setLink] = useState<number | null>(() => linkedPage(window.location.hash));
  useEffect(() => {
    const follow = () => {
      const id = linkedPage(window.location.hash);
      if (id !== null) setLink(id);
    };
    window.addEventListener("hashchange", follow);
    return () => window.removeEventListener("hashchange", follow);
  }, []);
  const workspaceRef = useRef<number | null>(null);
  workspaceRef.current = workspace;
  useEffect(() => {
    if (link === null || !token || workspaces === null) return;
    let cancelled = false;
    api
      .page(link)
      .then((info) => {
        if (cancelled) return;
        if (info.workspace_id !== undefined && info.workspace_id !== workspaceRef.current) setWorkspace(info.workspace_id);
        openPage(link);
      })
      .catch(() => {
        if (!cancelled) setNotice("Không mở được trang trong liên kết: trang đã bị xoá, hoặc bạn chưa được chia sẻ trang này.");
      })
      .finally(() => {
        if (!cancelled) setLink(null);
      });
    return () => {
      cancelled = true;
    };
  }, [link, token, workspaces, openPage]);
  // Trang đang mở luôn hiện trên thanh địa chỉ, để chép gửi cho người khác hay tải lại vẫn đúng trang.
  useEffect(() => {
    if (link !== null) return;
    const want = selected !== null ? `#/p/${selected}` : "";
    if (window.location.hash === want || (!want && !window.location.hash.startsWith("#/p/"))) return;
    window.history.replaceState(null, "", want || window.location.pathname + window.location.search);
  }, [selected, link]);

  const loadInbox = useCallback(() => {
    api
      .pendingApprovals()
      .then((result) => setReviews(result.approvals))
      .catch(() => undefined);
    api
      .notifications()
      .then((result) => setInbox({ unread: result.unread, items: result.notifications }))
      .catch(() => undefined);
  }, []);

  // Bản sửa gõ lúc ngoại tuyến tự đồng bộ khi có mạng lại.
  useEffect(() => (token ? startBackgroundSync() : undefined), [token]);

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
    setTour(null);
  }, []);

  // Phiên còn hạn không? Token hết hạn thì quay về trang đăng nhập.
  useEffect(() => {
    if (!token) return;
    api.me(token).catch(signOut);
  }, [token, signOut]);

  const loadWorkspaces = useCallback((prefer?: number) => {
    return api
      .workspaces()
      .then((list) => {
        setWorkspaces(list);
        // Chỉ giữ không gian đang chọn nếu người này thật sự là thành viên của nó.
        setWorkspace((current) => {
          const wanted = prefer ?? current;
          return wanted !== null && list.some((item) => item.id === wanted) ? wanted : (list[0]?.id ?? null);
        });
      })
      .catch((reason: Error) => setError(reason.message));
  }, []);

  const [invitations, setInvitations] = useState<Invitation[]>([]);
  const loadInvitations = useCallback(() => {
    api.myInvitations().then(setInvitations).catch(() => setInvitations([]));
  }, []);

  useEffect(() => {
    if (!token) {
      setWorkspaces(null);
      setInvitations([]);
      return;
    }
    void loadWorkspaces();
    loadInvitations();
  }, [token, loadWorkspaces, loadInvitations]);

  // Ghi chú viết thử trước khi đăng nhập (màn "Viết thử ngay"): đăng nhập xong — tài khoản mới hay cũ —
  // chuyển nó thành một trang riêng tư rồi mở ra. Lỗi thì ghi chú vẫn nằm trong tab để thử lại.
  const [guestMove, setGuestMove] = useState<"idle" | "moving" | "failed">("idle");
  /** Tải lại cây trang (gán sau khi `reload` được khai báo bên dưới). */
  const reloadTree = useRef<() => Promise<void>>(async () => {});
  const moveGuestNote = useCallback(() => {
    if (workspaces === null || loadGuestNote() === null) return;
    setGuestMove("moving");
    importGuestNote(api, workspaces, workspace)
      .then((result) => {
        setGuestMove("idle");
        if (!result) return;
        void loadWorkspaces(result.workspace.id).then(() => {
          // Vẫn không gian cũ thì cây trang không tự tải lại: tải lại để trang mới hiện ở thanh bên.
          void reloadTree.current();
          setSelected(result.page.id);
          setNotice(`Đã lưu ghi chú nháp “${result.page.title}” vào tài khoản (trang riêng tư của bạn).`);
        });
      })
      .catch(() => setGuestMove("failed"));
  }, [workspaces, workspace, loadWorkspaces]);
  useEffect(() => {
    if (token && workspaces !== null && guestMove === "idle" && loadGuestNote() !== null) moveGuestNote();
    // Chỉ chạy khi vừa đăng nhập / vừa tải xong danh sách không gian.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [token, workspaces]);

  /** Vừa chấp nhận lời mời: chuyển sang không gian đó, mở luôn trang được chia sẻ nếu có. */
  const joined = useCallback(
    (target: number, page: number | null, message: string) => {
      void loadWorkspaces(target).then(() => {
        if (page !== null) setSelected(page);
        else setSelected(null);
        setNotice(message);
      });
    },
    [loadWorkspaces],
  );

  const reload = useCallback(async () => {
    if (workspace === null) return;
    try {
      const [allRoots, sharedRoots] = await Promise.all([api.rootPages(workspace), api.sharedPages(workspace)]);
      // Trang người khác chia sẻ cho mình chỉ hiện ở mục "Được chia sẻ với tôi", không lặp lại.
      const sharedIds = new Set(sharedRoots.map((root) => root.id));
      const roots = allRoots.filter((root) => !sharedIds.has(root.id));
      const subtrees = await Promise.all(roots.map((root) => api.subtree(root.id)));
      const pages: PageNode[] = subtrees.flat();
      // Cây con không mang cờ "chung/riêng" của trang gốc: chép từ danh sách gốc sang.
      const flags = new Map(roots.map((root) => [root.id, root]));
      setTree(
        buildTree(pages, roots.map((root) => root.id)).map((node) => ({
          ...node,
          shared_with_workspace: flags.get(node.id)?.shared_with_workspace,
          mine: flags.get(node.id)?.mine,
        })),
      );
      // Trang được chia sẻ riêng kèm cây con của nó (cây chính không với tới vì không xem được cha).
      const sharedTrees = await Promise.all(sharedRoots.map((root) => api.subtree(root.id)));
      setShared(buildTree(sharedTrees.flat(), sharedRoots.map((root) => root.id)));
      setTrash(await api.trashedPages(workspace));
      setError(null);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Không đọc được cây trang");
    }
  }, [workspace]);
  reloadTree.current = reload;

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

  useEffect(() => {
    if (!token || workspace === null || tour !== null) return;
    const name: TourName | null = selected === null ? (tourSeen("app") ? null : "app") : tourSeen("app") && !tourSeen("page") ? "page" : null;
    if (name === null) return;
    // Chờ giao diện (cây trang, trình soạn thảo) dựng xong để tour khoanh đúng chỗ.
    const timer = window.setTimeout(() => setTour(name), name === "page" ? 900 : 500);
    return () => window.clearTimeout(timer);
  }, [token, workspace, selected, tour]);

  /** Tạo trang "không tên" rồi mở ngay, như Notion — tiêu đề sửa trực tiếp trên trang. */
  function createAndOpen(work: Promise<{ id: number }>) {
    work
      .then(async (created) => {
        await reload();
        setNotice(null);
        setFreshPage(created.id);
        setSelected(created.id);
      })
      .catch((reason: Error) => setError(reason.message));
  }

  function movePage(page: number, parent: number | null) {
    const node = findNode([...tree, ...shared], page);
    const from = node?.parent_id ?? null;
    api
      .movePage(page, parent)
      .then(() => {
        setMoved(node ? { page, title: node.title, from } : null);
        reload();
      })
      .catch((reason: Error) => setError(reason.message));
  }

  function undoMove() {
    if (!moved) return;
    const { page, from } = moved;
    setMoved(null);
    guard(api.movePage(page, from));
  }

  function guard<T>(work: Promise<T>) {
    work
      .then(() => reload())
      .catch((reason: Error) => setError(reason.message));
  }

  if (!token) return <SignedOut onSignedIn={setToken} />;

  if (workspaces !== null && workspaces.length === 0 && (guestMove === "moving" || (guestMove === "idle" && loadGuestNote() !== null))) {
    return (
      <main className="vn-signin">
        <p role="status">Đang lưu ghi chú nháp vào tài khoản…</p>
      </main>
    );
  }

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
          <InvitationsBanner invitations={invitations} onChanged={loadInvitations} onAccepted={joined} />
          <h1>{invitations.length > 0 ? "Hoặc tạo không gian của riêng bạn" : "Không gian làm việc đầu tiên"}</h1>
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
  // Mặc định riêng tư: ghi chú cá nhân không hiện cho cả nhóm nếu chưa chủ động chia sẻ.
  const newRootPage = (isPrivate = true) => {
    if (workspace === null) return;
    createAndOpen(api.createRootPage(workspace, "Trang không tên", isPrivate));
  };
  // Khách chỉ làm việc trong trang được mời: không tạo trang ngoài cùng (máy chủ cũng chặn).
  const isGuest = workspaces?.find((item) => item.id === workspace)?.role === "guest";
  const isAdmin = workspaces?.find((item) => item.id === workspace)?.role === "admin";
  /**
   * Trang chứa tệp nhập từ ngoài: một trang riêng tư "Tệp đã nhập" ở mục Của tôi, có rồi thì dùng
   * lại. Máy chủ luôn nhập tệp thành trang con của một trang, nên cần một trang chứa như thư mục.
   */
  const IMPORT_HOST = "Tệp đã nhập";
  const importHost = async (): Promise<number> => {
    const existing = tree.find((node) => node.title === IMPORT_HOST && node.shared_with_workspace === false);
    if (existing) return existing.id;
    if (workspace === null) throw new Error("Chưa chọn không gian");
    const created = await api.createRootPage(workspace, IMPORT_HOST, true);
    await reload();
    return created.id;
  };
  /** Tải mọi ghi chú đang xem được về máy (tệp nén Markdown); báo kết quả ở dải thông báo. */
  const downloadAll = async () => {
    if (workspace === null) return;
    setNotice("Đang chuẩn bị tệp…");
    try {
      const { blob, excluded } = await api.exportWorkspace(workspace);
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `${workspaceName || "vietnotion"}.zip`;
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
      setNotice(
        excluded
          ? `Đã tải về máy. ${excluded} trang không có trong tệp vì bạn không có quyền xem.`
          : "Đã tải mọi ghi chú về máy (tệp .zip).",
      );
    } catch (reason) {
      setNotice(reason instanceof Error ? reason.message : "Chưa tải được, thử lại sau nhé.");
    }
  };

  return (
    <div className="vn-app">
      <SkipLink target="vn-main" />
      {navOpen ? <div className="vn-scrim" aria-hidden="true" onClick={() => setNavOpen(false)} /> : null}
      <aside id="vn-side" className="vn-side" data-open={navOpen} aria-label="Thanh bên">
        <div className="vn-side-top">
          <div className="vn-side-brand">
            <Logo size={28} />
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
          {workspace !== null ? <SearchBox
              workspace={workspace}
              onOpen={(page, block) => {
                openPage(page);
                // Sau `openPage` (nó xoá đoạn cần cuộn tới) mới đặt đoạn của kết quả này.
                setFocusBlock(block ?? null);
              }}
            /> : null}
        </div>
        <nav className="vn-nav" aria-label="Điều hướng">
          <button
            type="button"
            className="vn-nav-item"
            aria-current={selected === null ? "page" : undefined}
            onClick={() => {
              setNotice(null);
              setSelected(null);
              setNavOpen(false);
            }}
          >
            <span className="vn-nav-icon"><Icon as={House} /></span>Trang chủ
          </button>
          <button type="button" className="vn-nav-item" onClick={() => newRootPage()} disabled={isGuest} title={isGuest ? "Khách chỉ làm việc trong trang được mời" : undefined}>
            <span className="vn-nav-icon"><Icon as={PenLine} /></span>Trang mới
          </button>
          <button type="button" className="vn-nav-item" onClick={() => setPicking(true)}>
            <span className="vn-nav-icon"><Icon as={LayoutTemplate} /></span>Thư viện mẫu
          </button>
          <button
            type="button"
            className="vn-nav-item"
            onClick={() => {
              setNavOpen(false);
              setImportingFile(true);
            }}
            disabled={isGuest}
            title={isGuest ? "Khách chỉ làm việc trong trang được mời" : "Word, Markdown, Notion, CSV"}
          >
            <span className="vn-nav-icon"><Icon as={Upload} /></span>Nhập tệp
          </button>
          {aiAvailable ? (
            <button
              type="button"
              className="vn-nav-item"
              aria-pressed={chat}
              onClick={() => setChat((open) => !open)}
            >
              <span className="vn-nav-icon is-ai"><Icon as={Sparkles} /></span>Hỏi VietNotion
            </button>
          ) : null}
          <button
            type="button"
            className="vn-nav-item"
            aria-expanded={bell}
            onClick={() => {
              setBell((open) => !open);
              loadInbox();
            }}
          >
            <span className="vn-nav-icon"><Icon as={Bell} /></span>Thông báo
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
                  {item.message ? (
                    <>
                      <Icon as={Zap} size={14} className="vn-inline-icon" /> {item.message} <span className="vn-hint">— {item.page_title}</span>
                    </>
                  ) : (
                    <>
                      <strong>{item.author ?? "Ai đó"}</strong> nhắc bạn trong <strong>{item.page_title}</strong>
                    </>
                  )}
                  {item.excerpt ? <span className="vn-hint">“{item.excerpt}”</span> : null}
                </button>
              ))}
            </div>
          ) : null}
          {reviews.length ? (
            <button type="button" className="vn-nav-item" onClick={() => setReviewList(true)}>
              <span className="vn-nav-icon"><Icon as={Stamp} /></span>Chờ tôi duyệt ({reviews.length})
            </button>
          ) : null}
          <button
            type="button"
            className="vn-nav-item"
            aria-expanded={settingsOpen}
            aria-controls="vn-settings"
            onClick={() => setSettingsOpen((open) => !open)}
          >
            <span className="vn-nav-icon"><Icon as={Settings} /></span>Cài đặt
            <span className="vn-nav-chevron" data-open={settingsOpen}><Icon as={ChevronDown} size={14} /></span>
          </button>
          {settingsOpen ? (
            <div id="vn-settings" className="vn-nav-sub">
              <button type="button" className="vn-nav-item" onClick={() => setPeople(true)}>
                <span className="vn-nav-icon"><Icon as={Users} /></span>Thành viên
              </button>
              {isAdmin ? (
                <button type="button" className="vn-nav-item" onClick={() => setBackingUp(true)}>
                  <span className="vn-nav-icon"><Icon as={Archive} /></span>Sao lưu
                </button>
              ) : null}
              {workspace !== null ? (
                <button type="button" className="vn-nav-item" onClick={() => void downloadAll()}>
                  <span className="vn-nav-icon"><Icon as={ArrowDownToLine} /></span>Tải ghi chú về máy
                </button>
              ) : null}
              <button type="button" className="vn-nav-item" onClick={() => setAiSettings(true)}>
                <span className="vn-nav-icon"><Icon as={Sparkles} /></span>Trợ lý AI
              </button>
              <button type="button" className="vn-nav-item" onClick={() => setIntegrating(true)}>
                <span className="vn-nav-icon"><Icon as={Plug} /></span>Tích hợp
              </button>
              {isAdmin ? (
                <button type="button" className="vn-nav-item" onClick={() => setAuditing(true)}>
                  <span className="vn-nav-icon"><Icon as={ScrollText} /></span>Nhật ký
                </button>
              ) : null}
            </div>
          ) : null}
        </nav>
        <div className="vn-side-scroll">
          <Sidebar
            tree={tree}
            shared={shared}
            trash={trash}
            selected={selected}
            onSelect={openPage}
            workspaceName={workspaceName}
            onCreateRoot={isGuest ? undefined : newRootPage}
            onCreateChild={(parent) => createAndOpen(api.createChild(parent, "Trang không tên"))}
            onTrash={(page) => {
              if (!window.confirm("Chuyển trang này (và các trang bên trong) vào thùng rác? Bạn vẫn lấy lại được.")) return;
              if (selected === page) setSelected(null);
              guard(api.trashPage(page));
            }}
            onRestore={(page) => guard(api.restorePage(page))}
            onMove={movePage}
          />
        </div>
        <div className="vn-side-foot">
          <span className="vn-avatar" aria-hidden="true">
            {(myName ?? "?").slice(0, 1).toUpperCase()}
          </span>
          <span className="vn-me">{myName ?? "…"}</span>
          <ThemeButton />
          <button
            type="button"
            className="vn-icon-button vn-tour-button"
            aria-label="Hướng dẫn"
            title="Hướng dẫn"
            onClick={() => {
              setNavOpen(false);
              setTour(selected !== null ? "page" : "app");
            }}
          >
            <Icon as={CircleHelp} />
          </button>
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

      {reviewList ? (
        <Panel title="Tài liệu chờ tôi duyệt" onClose={() => setReviewList(false)}>
          <ul className="vn-review-list">
            {reviews.map((item) => (
              <li key={item.id}>
                <button
                  type="button"
                  onClick={() => {
                    setReviewList(false);
                    if (item.workspace_id !== workspace) setWorkspace(item.workspace_id);
                    openPage(item.page_id);
                  }}
                >
                  {item.title || "Không tên"}
                </button>{" "}
                <span className="vn-hint">
                  từ {item.requested_by_name}, {new Date(item.requested_at).toLocaleString("vi-VN")}
                </span>
              </li>
            ))}
          </ul>
          <p className="vn-hint">Mở trang, rồi chọn “⋯ → Duyệt tài liệu” để đồng ý hoặc trả lại.</p>
        </Panel>
      ) : null}

      {integrating && workspace !== null ? (
        <IntegrationsPanel
          workspace={workspace}
          isAdmin={workspaces?.find((item) => item.id === workspace)?.role === "admin"}
          onClose={() => setIntegrating(false)}
        />
      ) : null}

      {backingUp && workspace !== null ? (
        <BackupPanel
          workspace={workspace}
          workspaceName={workspaceName}
          onClose={() => setBackingUp(false)}
          onRestored={(root) => {
            setBackingUp(false);
            void reload();
            openPage(root);
          }}
        />
      ) : null}

      {auditing && workspace !== null ? (
        <AuditPanel
          workspace={workspace}
          workspaceName={workspaceName}
          onOpen={(page) => {
            setAuditing(false);
            openPage(page);
          }}
          onClose={() => setAuditing(false)}
        />
      ) : null}

      <main id="vn-main" className="vn-main">
        <div className="vn-mobile-bar">
          <button
            type="button"
            className="vn-icon-button"
            aria-label="Mở thanh bên"
            aria-controls="vn-side"
            aria-expanded={navOpen}
            onClick={() => setNavOpen(true)}
          >
            <Icon as={Menu} size={20} />
          </button>
          <span className="vn-mobile-title">{workspaceName}</span>
        </div>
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
        {moved ? (
          <p className="vn-banner vn-notice" role="status">
            <span>Đã chuyển trang “{moved.title || "Không tên"}”.</span>
            <button type="button" onClick={undoMove}>
              Hoàn tác
            </button>
            <button type="button" onClick={() => setMoved(null)}>
              Đóng
            </button>
          </p>
        ) : null}
        <InvitationsBanner invitations={invitations} onChanged={loadInvitations} onAccepted={joined} />
        {guestMove === "moving" ? (
          <p className="vn-banner vn-notice" role="status">
            <span>Đang lưu ghi chú nháp vào tài khoản…</span>
          </p>
        ) : null}
        {guestMove === "failed" ? (
          <p className="vn-banner vn-error-bar" role="alert">
            <span>Chưa lưu được ghi chú nháp vào tài khoản. Ghi chú vẫn còn trong tab này, đừng đóng tab.</span>
            <button type="button" onClick={moveGuestNote}>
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
            fresh={selected === freshPage}
            page={selected}
            title={selectedTitle ?? "Trang"}
            workspace={workspace}
            workspaceName={workspaceName}
            trail={trailOf([...tree, ...shared], selected)}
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
            onNewPage={() => newRootPage()}
            onTemplates={() => setPicking(true)}
            onImport={isGuest ? undefined : () => setImportingFile(true)}
            onAsk={aiAvailable ? () => setChat(true) : undefined}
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
      ) : aiAvailable ? (
        <button
          type="button"
          className="vn-ai-fab"
          aria-label="Hỏi VietNotion"
          title="Hỏi VietNotion"
          onClick={() => setChat(true)}
        >
          <Icon as={Sparkles} size={20} />
        </button>
      ) : null}

      {tour ? <Tour key={`${tour}:${selected ?? ""}`} steps={tour === "page" ? PAGE_TOUR : APP_TOUR} onClose={closeTour} /> : null}

      {aiSettings ? <AiSettingsDialog onClose={() => setAiSettings(false)} /> : null}

      {importingFile && workspace !== null ? (
        <ImportPanel
          prepare={importHost}
          hostTitle={IMPORT_HOST}
          onClose={() => setImportingFile(false)}
          onFinished={(message, host) => {
            setImportingFile(false);
            // Mở thẳng bài vừa nhập (trang con mới nhất của trang chứa); không tìm được thì mở trang chứa.
            void Promise.all([reload(), api.subtree(host).catch(() => [])]).then(([, pages]) => {
              const newest = pages
                .filter((item) => item.parent_id === host)
                .reduce<number | null>((best, item) => (best === null || item.id > best ? item.id : best), null);
              openPage(newest ?? host);
              setNotice(message);
            });
          }}
        />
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
    </div>
  );
}

