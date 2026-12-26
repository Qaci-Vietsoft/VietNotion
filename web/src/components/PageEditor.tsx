import { useCreateBlockNote } from "@blocknote/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { api, NetworkError, type ApprovalState, type PageComment, type PageRef, type PageRole } from "../api";
import { editorOptions } from "../editor/createEditor";
import { blocksToDoc, editorBlockId, docToBlocks, type ServerBlock } from "../editor/serialize";
import type { VietNotionPartialBlock } from "../editor/schema";
import { setDiagramPage } from "../editor/diagramRuntime";
import { sameAsServer, savePage, SaveQueue, titleFromFirstLine, UNTITLED, type IdMap } from "../pageSync";
import { isComposing } from "../editor/ime";
import { TextSelection } from "@tiptap/pm/state";
import { AssistantPanel } from "./AssistantPanel";
import { CommentsPanel, type Anchor } from "./CommentsPanel";
import { dropEdit, isOffline, pendingEdit, type PendingEdit } from "../offline";
import { resolveConflict, stash, syncPage } from "../offlineSync";
import { bodyText } from "../collab/text";
import { holdPage, releasePage } from "../collab/hold";
import { useCollab } from "../collab/useCollab";
import { DatabaseView } from "./DatabaseView";
import { EditorSurface } from "./EditorSurface";
import { HistoryPanel } from "./HistoryPanel";
import { ImportPanel } from "./ImportPanel";
import { LinksPanel } from "./LinksPanel";
import { ApprovalPanel } from "./ApprovalPanel";
import { SharePanel } from "./SharePanel";
import type { LucideIcon } from "lucide-react";
import { ArrowDownToLine, BookOpen, Database, History, Icon, LayoutTemplate, MessageSquare, MoreHorizontal, Save, Sparkles, Stamp, Undo2, Upload } from "./icons";

type SaveState = "idle" | "saving" | "saved" | "error" | "local";

/** Khoảng chờ trước khi tự lưu, tính từ lần sửa cuối. */
const AUTOSAVE_DELAY_MS = 900;
/** Khi đang sửa chung, phần cấu trúc lưu sớm hơn để khối mới sớm có chữ chung với người khác. */
const SHARED_SAVE_DELAY_MS = 250;

export function PageEditor({
  page,
  title,
  workspace,
  workspaceName = "",
  trail = [],
  pages,
  onOpen,
  onImported,
  onRenamed,
  isDatabase = false,
  onCreatedChild,
  focusComment = null,
  focusBlock = null,
  fresh = false,
}: {
  /** Trang vừa được tạo: chọn sẵn ô tiêu đề để gõ tên ngay, khỏi phải xoá "Trang không tên". */
  fresh?: boolean;
  /** Mở từ một thông báo: mở khung nhận xét và cuộn tới nhận xét này. */
  focusComment?: number | null;
  /** Khối cần cuộn tới sau khi mở trang (mở từ kết quả của Hỏi VietNotion). */
  focusBlock?: number | null;
  /** Trang là bảng dữ liệu: hiện bảng thay cho trình soạn thảo. */
  isDatabase?: boolean;
  /** Vừa tạo một trang con (ví dụ bảng dữ liệu): cây trang đọc lại rồi mở trang đó. */
  onCreatedChild?: (page: number) => void;
  page: number;
  title: string;
  /** Cần để liệt kê thành viên không gian khi chia sẻ trang. */
  workspace: number;
  /** Hiện ở đường dẫn trên thanh trên cùng. */
  workspaceName?: string;
  /** Các trang cha, từ ngoài vào trong, để breadcrumb chỉ đúng chỗ trang đang nằm. */
  trail?: Array<{ id: number; title: string }>;
  /** Đổi tên hay đổi quyền xong thì cây trang bên trái phải đọc lại. */
  onRenamed?: () => void;
  /** Mọi trang trong không gian, để chọn đích khi thêm liên kết. */
  pages: PageRef[];
  onOpen: (page: number) => void;
  /** Nhập tệp tạo ra trang con mới, nên cây trang bên trái phải đọc lại. */
  onImported?: () => void;
}) {
  const saved = useRef<ServerBlock[]>([]);
  // Id BlockNote → id máy chủ của khối gõ trong phiên, để lần lưu sau sửa đúng khối đó.
  const knownIds = useRef<IdMap>(new Map());
  const timer = useRef<number | undefined>(undefined);
  const [state, setState] = useState<SaveState>("idle");
  const [error, setError] = useState<string | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [history, setHistory] = useState(false);
  const [sharing, setSharing] = useState(false);
  const [importing, setImporting] = useState(false);
  const [assistant, setAssistant] = useState(false);
  const [lastEdit, setLastEdit] = useState<number | null>(null);
  const [loading, setLoading] = useState(true);
  const [menu, setMenu] = useState(false);
  // Chế độ đọc (NOT-10.1): chỉ còn nội dung, chữ lớn, không thanh bên; Esc để thoát.
  const [reading, setReading] = useState(false);
  // Duyệt tài liệu: chip trạng thái cạnh nút Chia sẻ, và hộp thoại duyệt.
  const [approving, setApproving] = useState(false);
  const [approval, setApproval] = useState<ApprovalState | null>(null);
  const refreshApproval = useCallback(() => {
    api.approval(page).then(setApproval).catch(() => setApproval(null));
  }, [page]);
  useEffect(() => {
    setApproval(null);
    if (!isDatabase) refreshApproval();
  }, [refreshApproval, isDatabase]);
  useEffect(() => {
    if (!reading) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setReading(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [reading]);
  // Đổi sang trang khác thì về lại chế độ thường.
  useEffect(() => setReading(false), [page]);
  const [commenting, setCommenting] = useState(focusComment !== null);
  const [openComments, setOpenComments] = useState<PageComment[]>([]);
  // Người khác vừa lưu trang này: kéo bản mới về khi người dùng rảnh tay (xem `pullRemote`).
  const pullRef = useRef<() => void>(() => undefined);
  const [flash, setFlash] = useState<number | null>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [draftTitle, setDraftTitle] = useState(title);
  // Tiêu đề theo máy chủ: trang không nằm trong cây (như hàng của bảng dữ liệu) vẫn hiện đúng tên.
  const [savedTitle, setSavedTitle] = useState(title);
  /** Bản mới nhất của hai tên cho việc tự đặt tên chạy sau mỗi lần lưu (khỏi đọc nhầm giá trị cũ). */
  const titles = useRef({ saved: title, draft: title });
  titles.current = { saved: savedTitle, draft: draftTitle };
  const titleRef = useRef<HTMLTextAreaElement>(null);
  // Vai trò của người đang xem trên trang. Chưa biết thì coi như chỉ xem: thà chậm cho sửa một
  // nhịp còn hơn gửi một lần lưu mà máy chủ sẽ từ chối.
  const [role, setRole] = useState<PageRole | null>(null);
  // Ngoại tuyến thì không sửa: không có máy chủ nhận, gõ vào chỉ để mất (xem `offline.ts`).
  const [offline, setOffline] = useState(isOffline());
  useEffect(() => {
    const down = () => setOffline(true);
    const up = () => setOffline(false);
    window.addEventListener("vn-offline", down);
    window.addEventListener("vn-online", up);
    return () => {
      window.removeEventListener("vn-offline", down);
      window.removeEventListener("vn-online", up);
    };
  }, []);
  // Sửa chữ của trang vẫn được khi ngoại tuyến (bản sửa nằm trên máy, xem `offlineSync.ts`);
  // mọi thao tác khác cần máy chủ nên vẫn khoá.
  const canWrite = role === "editor" || role === "owner";
  const canEdit = !offline && canWrite;
  const [waiting, setWaiting] = useState<PendingEdit | null>(null);
  const canManage = role === "owner";
  const canEditRef = useRef(false);
  canEditRef.current = canWrite;
  // Bật trong lúc chính app thay nội dung khung soạn thảo (nạp trang, nạp lại). BlockNote báo
  // `onChange` cho cả những lần đó; không chặn thì app tưởng người dùng vừa sửa và tự lưu — kể
  // cả khi người đó chỉ có quyền xem, và màn hình hiện "Không đủ quyền" dù họ chưa bấm gì.
  const applying = useRef(false);

  // Tải ảnh lên kho tệp của trang. Khối ảnh của BlockNote nhận lại chính tham chiếu đó, nên nội
  // dung trang vẫn chỉ giữ tham chiếu — máy chủ từ chối `data:`.
  const pageRef = useRef(page);
  pageRef.current = page;
  const upload = useCallback(
    (file: File) => api.uploadAttachment(pageRef.current, file),
    [],
  );

  const options = useMemo(() => editorOptions({ upload }), [upload]);
  const editor = useCreateBlockNote(options, [options]);

  // Bật khi trang đã nạp xong và `saved` khớp khung soạn thảo; sửa chung chỉ đối chiếu từ lúc đó.
  const ready = useRef(false);
  // Đã làm một thao tác cấu trúc (thêm/xoá/chuyển khối…) lúc mất kết nối sửa chung: bản trên máy
  // phải đi đường đồng bộ cũ (có kiểm xung đột), không thể để CRDT gộp.
  const structuralOffline = useRef(false);
  const resumedRef = useRef<() => void>(() => undefined);
  const {
    viewers,
    status: collabStatus,
    collab,
    reconcile,
  } = useCollab({
    page,
    editor,
    saved,
    known: knownIds,
    applying,
    ready,
    pull: () => pullRef.current(),
    onResumed: () => resumedRef.current(),
  });

  /** Nạp lại khối từ máy chủ: dùng sau khôi phục phiên bản và sau khi AI chèn hoặc hoàn tác. */
  const reloadBlocks = useCallback(async () => {
    const blocks = await api.blocks(page);
    saved.current = blocks;
    applying.current = true;
    try {
      editor.replaceBlocks(editor.document, blocksToDoc(blocks) as VietNotionPartialBlock[]);
    } finally {
      applying.current = false;
    }
    // Khôi phục/AI chèn xong thì máy chủ phát lại chữ qua CRDT: đợi nó tới rồi mới đối chiếu.
    collab.current?.bridge.expect(bodyText(blocks));
    ready.current = true;
  }, [editor, page, collab]);

  // Trạng thái để biết lúc nào "rảnh tay": không có chữ chờ lưu, không đang lưu.
  const pendingSave = useRef(false);
  const saving = useRef(false);
  const editCount = useRef(0);
  const pullWanted = useRef(false);
  // Mỗi lúc một lần lưu (xem `SaveQueue`); hết việc mới kéo thay đổi của người khác về.
  const queue = useRef(new SaveQueue(() => {
    if (pullWanted.current) pullRef.current();
  }));

  const flush = useCallback(async () => {
    if (!canEditRef.current) return;
    await queue.current.run(async () => {
      pendingSave.current = false;
      saving.current = true;
      try {
        await flushNow();
      } finally {
        saving.current = false;
      }
      await nameFromFirstLine();
    });
  }, [editor, page]); // eslint-disable-line react-hooks/exhaustive-deps

  const flushNow = async () => {
    setState("saving");
    const keepOnDevice = async () => {
      await stash(page, editor.document, saved.current);
      setWaiting((await pendingEdit(page)) ?? null);
      setState("local");
      setError(null);
    };
    try {
      const shared = collab.current;
      if (shared && shared.session.canSend) {
        // Chữ ở các khối đã lưu đi thẳng qua CRDT; đối chiếu lần cuối trước khi quyết định lưu gì.
        shared.bridge.reconcile();
        if (shared.bridge.inSync()) {
          // Chỉ sửa chữ (hoặc không đổi gì): chữ đã nằm trong CRDT, máy chủ tự lưu khi nhận.
          if (shared.session.live) {
            setState("saved");
            setError(null);
            return;
          }
          // Mất kết nối sửa chung: giữ trên máy, nối lại thì CRDT gộp (xem `collab/hold.ts`).
          holdPage(page);
          return await keepOnDevice();
        }
        if (!shared.session.live) structuralOffline.current = true;
      }
      if (isOffline()) return await keepOnDevice();
      saved.current = await savePage(page, saved.current, docToBlocks(editor.document), knownIds.current);
      // Máy chủ phát lại chữ mới qua CRDT sau lần lưu này; đợi nó tới để khỏi tưởng người khác sửa ngược.
      shared?.bridge.expect(bodyText(saved.current));
      setState("saved");
      setError(null);
    } catch (reason) {
      if (reason instanceof NetworkError) return await keepOnDevice().catch(() => setState("error"));
      setState("error");
      // Đang sửa mà trang bị người khác bỏ vào thùng rác, hay mình vừa bị thu quyền: nói rõ thay vì
      // "Lỗi lưu" chung chung, để người dùng biết chép phần vừa gõ ra trước khi rời trang.
      const status = (reason as { status?: number } | null)?.status;
      if (status === 404 || status === 403) {
        setError(
          status === 404
            ? "Trang này vừa bị bỏ vào thùng rác hoặc bạn không còn quyền xem. Phần vừa gõ chưa được lưu — hãy chép ra trước khi rời trang."
            : "Bạn không còn quyền sửa trang này. Phần vừa gõ chưa được lưu — hãy chép ra trước khi rời trang.",
        );
        return;
      }
      setError(reason instanceof Error ? reason.message : "Lưu không xong");
    }
  };

  // Khối sơ đồ PlantUML dựng ở máy chủ nên cần biết nó đang ở trang nào.
  useEffect(() => {
    setDiagramPage(page);
    return () => setDiagramPage(null);
  }, [page]);

  // Nạp nội dung mỗi khi đổi trang.
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setRole(null);
    ready.current = false;
    syncPage(page)
      .catch(() => "offline")
      .then(() => Promise.all([api.page(page), api.blocks(page), pendingEdit(page)]))
      .then(([info, blocks, local]) => {
        if (cancelled) return;
        setWaiting(local ?? null);
        setRole(info.role);
        api
          .comments(page)
          .then((list) => !cancelled && setOpenComments(list))
          .catch(() => undefined);
        setSavedTitle(info.title);
        setDraftTitle(info.title);
        saved.current = blocks;
        applying.current = true;
        try {
          editor.replaceBlocks(
            editor.document,
            // Còn bản sửa chờ đồng bộ thì hiện bản đó, không hiện bản máy chủ cũ hơn.
            (local ? (local.doc as VietNotionPartialBlock[]) : (blocksToDoc(blocks) as VietNotionPartialBlock[])),
          );
        } finally {
          applying.current = false;
        }
        setState(local && !local.conflict ? "local" : "idle");
        setError(null);
        // Bản sửa chờ đồng bộ (`local`) hiển thị khác bản máy chủ: chưa cho CRDT đối chiếu với nó.
        ready.current = !local;
        if (!local) reconcile();
        if (focusBlock !== null) {
          // Đợi trình soạn thảo vẽ xong khối rồi mới cuộn và nháy nền đoạn được tìm thấy.
          // Nháy bằng quy tắc CSS theo id khối, không gắn class vào DOM: ProseMirror xoá ngay mọi
          // class lạ trên phần nó quản.
          window.setTimeout(() => {
            // Đoạn nằm trong bảng thì nháy cả bảng (khối của trình soạn thảo mang mã hàng đầu).
            const target = editorBlockId(blocks, focusBlock);
            document.querySelector(`.vn-editor [data-id="${target}"]`)?.scrollIntoView?.({ block: "center" });
            setFlash(target);
            window.setTimeout(() => setFlash(null), 3400);
          }, 80);
        }
      })
      .catch((reason: Error) => !cancelled && setError(reason.message))
      .finally(() => !cancelled && setLoading(false));
    return () => {
      cancelled = true;
    };
  }, [editor, page, focusBlock]);

  // Đồng bộ xong (nền) cho trang đang mở: nạp lại để thấy bản đã hợp nhất.
  useEffect(() => {
    const done = () => {
      void pendingEdit(page).then(async (left) => {
        setWaiting(left ?? null);
        if (!left) {
          await reloadBlocks().catch(() => undefined);
          setState("saved");
        }
      });
    };
    window.addEventListener("vn-synced", done);
    return () => window.removeEventListener("vn-synced", done);
  }, [page, reloadBlocks]);

  async function settle(keep: "mine" | "server") {
    try {
      await resolveConflict(page, keep);
      setWaiting(null);
      await reloadBlocks();
      setState("saved");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Không giải quyết được xung đột");
      if (keep === "server") await dropEdit(page).catch(() => undefined);
    }
  }

  // Tự lưu sau khi người dùng ngừng gõ. Không lưu trong lúc bộ gõ đang ghép chữ: lưu giữa lúc
  // ghép chữ sẽ vẽ lại khối đang soạn và làm mất âm tiết.
  useEffect(() => {
    const unsubscribe = editor.onChange(() => {
      if (applying.current || !canEditRef.current) return;
      editCount.current += 1;
      pendingSave.current = true;
      // Chữ gõ đi ngay qua CRDT (người khác thấy tức thì); phần cấu trúc còn lại mới chờ lưu.
      reconcile();
      if (editor.prosemirrorView?.composing) return;
      window.clearTimeout(timer.current);
      const live = collab.current?.session.live;
      timer.current = window.setTimeout(() => void flush(), live ? SHARED_SAVE_DELAY_MS : AUTOSAVE_DELAY_MS);
    });
    return () => {
      unsubscribe?.();
      window.clearTimeout(timer.current);
    };
  }, [editor, flush, reconcile, collab]);

  /**
   * Kéo thay đổi người khác vừa lưu về màn hình này — chỉ khi rảnh tay (không có chữ chờ lưu, không
   * đang lưu, bộ gõ không đang ghép chữ), giữ nguyên vị trí con trỏ. Đang bận thì hẹn lại sau lần
   * lưu kế tiếp. Nhờ vậy hai người mở cùng trang thấy chữ của nhau sau khoảng một giây và lần lưu
   * của người này không xoá hay đổi ngược chữ của người kia (xem `savePage`).
   */
  const pullRemote = useCallback(async () => {
    const view = editor.prosemirrorView;
    if (applying.current || loading) return;
    if (pendingSave.current || saving.current || (view && isComposing(view))) {
      pullWanted.current = true;
      return;
    }
    pullWanted.current = false;
    const before = editCount.current;
    const server = await api.blocks(page).catch(() => null);
    if (!server) return;
    if (editCount.current !== before || pendingSave.current || saving.current) {
      pullWanted.current = true;
      return;
    }
    if (sameAsServer(docToBlocks(editor.document), server)) {
      saved.current = server;
      return;
    }
    const selection = view?.state.selection;
    const focused = view?.hasFocus() ?? false;
    applying.current = true;
    try {
      editor.replaceBlocks(editor.document, blocksToDoc(server) as VietNotionPartialBlock[]);
    } finally {
      applying.current = false;
    }
    saved.current = server;
    if (view && focused && selection) {
      const size = view.state.doc.content.size;
      const clamp = (at: number) => Math.max(1, Math.min(at, size - 1));
      try {
        view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, clamp(selection.from), clamp(selection.to))));
      } catch {
        // Vị trí cũ không còn hợp lệ trong bản mới: để con trỏ ở chỗ trình soạn thảo đặt.
      }
    }
  }, [editor, page, loading]);
  pullRef.current = () => void pullRemote();
  // Nối lại kênh sửa chung: CRDT đã gộp chữ gõ lúc mất kết nối; bản chờ trên máy hết việc (trừ khi
  // có thao tác cấu trúc, lúc đó để đường đồng bộ cũ kiểm xung đột).
  resumedRef.current = () => {
    releasePage(page);
    if (structuralOffline.current) {
      structuralOffline.current = false;
      return;
    }
    void dropEdit(page)
      .then(() => {
        setWaiting(null);
        setState((current) => (current === "local" ? "saved" : current));
      })
      .catch(() => undefined);
  };

  useEffect(() => {
    setDraftTitle(title);
    setSavedTitle(title);
  }, [title]);

  // Trang vừa tạo: nạp xong là chọn cả tiêu đề, gõ phím đầu tiên là thay tên luôn.
  const freshDone = useRef(false);
  useEffect(() => {
    if (!fresh || freshDone.current || loading || !canEdit) return;
    freshDone.current = true;
    titleRef.current?.focus();
    titleRef.current?.select();
  }, [fresh, loading, canEdit]);

  // Giãn ô tiêu đề theo nội dung (kể cả khi khung chat mở làm cột trang hẹp lại).
  useEffect(() => {
    const box = titleRef.current;
    if (!box) return;
    const fit = () => {
      box.style.height = "auto";
      box.style.height = `${box.scrollHeight}px`;
    };
    fit();
    const observer = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(fit);
    observer?.observe(box);
    return () => observer?.disconnect();
  }, [draftTitle]);

  useEffect(() => {
    if (!menu) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !menuRef.current?.contains(event.target as Node)) {
        setMenu(false);
      }
    };
    document.addEventListener("mousedown", close);
    document.addEventListener("keydown", close);
    return () => {
      document.removeEventListener("mousedown", close);
      document.removeEventListener("keydown", close);
    };
  }, [menu]);

  /**
   * Trang vẫn mang tên mặc định mà đã có chữ: đặt tên theo dòng đầu tiên. Không đụng khi người dùng
   * đang gõ tên (ô tiêu đề đang mở) hay đã tự đặt tên.
   */
  async function nameFromFirstLine() {
    if (!canEditRef.current) return;
    const { saved, draft } = titles.current;
    if (saved !== UNTITLED || draft !== saved || document.activeElement === titleRef.current) return;
    const next = titleFromFirstLine(editor.document as never);
    if (!next) return;
    try {
      await api.renamePage(page, next);
      setSavedTitle(next);
      setDraftTitle(next);
      onRenamed?.();
    } catch {
      // Không đặt được tên tự động thì thôi; người dùng vẫn tự đặt được.
    }
  }

  /** Lưu tiêu đề khi rời ô tiêu đề hoặc bấm Enter; rỗng thì trả về tên cũ. */
  function commitTitle() {
    const next = draftTitle.trim();
    if (!canEdit || next === savedTitle || next === "") {
      setDraftTitle(savedTitle);
      return;
    }
    api
      .renamePage(page, next)
      .then(() => {
        setSavedTitle(next);
        onRenamed?.();
      })
      .catch((reason: Error) => {
        setDraftTitle(savedTitle);
        setError(reason.message);
      });
  }

  /** Khối đang đặt con trỏ, quy về id máy chủ — để nhận xét neo đúng đoạn. */
  const currentAnchor = useCallback((): Anchor => {
    try {
      const block = editor.getTextCursorPosition().block;
      const id = /^\d+$/.test(block.id) ? Number(block.id) : (knownIds.current.get(block.id) ?? null);
      const text = saved.current.find((item) => item.id === id)?.content ?? "";
      return { id: text ? id : null, text };
    } catch {
      return { id: null, text: "" };
    }
  }, [editor]);

  /** Mục trong menu "⋯": đóng menu rồi mới làm việc. */
  const item = (icon: LucideIcon, label: string, run: () => void) => (
    <button
      type="button"
      role="menuitem"
      onClick={() => {
        setMenu(false);
        run();
      }}
    >
      <span className="vn-nav-icon"><Icon as={icon} /></span>
      {label}
    </button>
  );

  async function download(format: "markdown" | "html" | "pdf") {
    try {
      const body = await api.exportPage(page, format);
      const extension = format === "markdown" ? "md" : format;
      const name = `${title.replace(/[^\p{L}\p{N}]+/gu, "-")}.${extension}`;
      let blob: Blob;
      if (format === "pdf") {
        // `export/pdf` trả JSON với tệp nằm ở `content_base64`, không phải byte thô.
        const binary = atob(body.content_base64 ?? "");
        const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
        blob = new Blob([bytes], { type: "application/pdf" });
      } else {
        blob = new Blob([body.content ?? ""], {
          type: format === "html" ? "text/html" : "text/markdown",
        });
      }
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = name;
      link.click();
      URL.revokeObjectURL(url);
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : "Xuất không xong");
    }
  }

  return (
    <section className="vn-page" data-reading={reading}>
      {reading ? (
        <button type="button" className="vn-reading-exit" onClick={() => setReading(false)}>
          Thoát chế độ đọc (Esc)
        </button>
      ) : null}
      <div className="vn-topbar">
        <nav className="vn-crumb" aria-label="Vị trí trang">
          {workspaceName ? (
            <>
              <span className="vn-crumb-space">{workspaceName}</span>
              <span className="vn-crumb-space" aria-hidden="true">/</span>
            </>
          ) : null}
          {trail.map((step, index) => (
            <span key={step.id} className="vn-crumb-step" data-last-parent={index === trail.length - 1 || undefined}>
              <button type="button" onClick={() => onOpen(step.id)}>
                {step.title || "Trang không tên"}
              </button>
              <span aria-hidden="true">/</span>
            </span>
          ))}
          <strong aria-current="page">{draftTitle || title}</strong>
        </nav>
        {approval?.current ? (
          <span className="vn-approval-chip" data-status="pending" title="Tài liệu đang chờ duyệt">
            Chờ duyệt
          </span>
        ) : approval?.approved_and_unchanged ? (
          <span className="vn-approval-chip" data-status="approved" title="Nội dung hiện tại là bản đã được duyệt">
            Đã duyệt
          </span>
        ) : approval?.history[0]?.status === "returned" ? (
          <span className="vn-approval-chip" data-status="returned" title={approval.history[0].reason ?? ""}>
            Bị trả lại
          </span>
        ) : null}
        <span className="vn-save-state" data-state={collabStatus === "offline" && canWrite ? "local" : state}>
          {collabStatus === "offline" && canWrite
            ? "Mất kết nối sửa chung, chữ giữ trên máy"
            : state === "saving"
            ? "Đang lưu…"
            : state === "local"
              ? "Đã lưu trên máy, chờ đồng bộ"
              : state === "saved"
              ? "Đã lưu"
              : state === "error"
                ? "Lỗi lưu"
                : loading
                  ? "Đang mở…"
                  : role === "viewer"
                    ? "Chỉ xem"
                    : role === "commenter"
                      ? "Chỉ nhận xét"
                      : ""}
        </span>
        {viewers.length ? (
          <span className="vn-presence" aria-label={`Đang xem: ${viewers.map((v) => v.name).join(", ")}`}>
            {viewers.slice(0, 4).map((viewer) => (
              <span key={viewer.user_id} className="vn-avatar" title={`${viewer.name} đang xem`}>
                {viewer.name.slice(0, 1).toUpperCase()}
              </span>
            ))}
            {viewers.length > 4 ? <span className="vn-hint">+{viewers.length - 4}</span> : null}
          </span>
        ) : null}
        {role !== null ? (
          <button
            type="button"
            aria-pressed={commenting}
            title="Nhận xét"
            aria-label={openComments.length ? `Nhận xét (${openComments.length} đang mở)` : "Nhận xét"}
            className="vn-icon-button"
            onClick={() => setCommenting((open) => !open)}
          >
            <Icon as={MessageSquare} />
            {openComments.length ? <span className="vn-count">{openComments.length}</span> : null}
          </button>
        ) : null}
        {canManage ? (
          <button type="button" className="vn-share-button" onClick={() => setSharing(true)}>
            Chia sẻ
          </button>
        ) : null}
        <button type="button" className="vn-icon-button" title="Lịch sử phiên bản" aria-label="Lịch sử" onClick={() => setHistory(true)}>
          <Icon as={History} />
        </button>
        <div className="vn-menu-anchor" ref={menuRef}>
          <button
            type="button"
            aria-label="Thêm thao tác"
            aria-haspopup="menu"
            aria-expanded={menu}
            className="vn-icon-button"
            onClick={() => setMenu((open) => !open)}
          >
            <Icon as={MoreHorizontal} />
          </button>
          {menu ? (
            <div className="vn-menu" role="menu">
              {canEdit ? item(Sparkles, "Trợ lý AI: viết, tóm tắt, dịch", () => setAssistant(true)) : null}
              {canEdit && lastEdit !== null
                ? item(Undo2, "Hoàn tác gợi ý", () => {
                    api
                      .undoAiEdit(page, lastEdit)
                      .then((result) => {
                        setLastEdit(null);
                        setNote(`Đã bỏ ${result.removed_block_ids.length} khối do AI chèn.`);
                        return reloadBlocks();
                      })
                      .catch((reason: Error) => setError(reason.message));
                  })
                : null}
              {canEdit ? item(Upload, "Nhập tệp", () => setImporting(true)) : null}
              {canEdit
                ? item(Database, "Tạo bảng dữ liệu con", () => {
                    api
                      .createChild(page, "Bảng dữ liệu không tên")
                      .then(async (child) => {
                        await api.createDatabase(child.id, [
                          { name: "Trạng thái", kind: "select" },
                          { name: "Người phụ trách", kind: "text" },
                          { name: "Hạn", kind: "date" },
                        ]);
                        onCreatedChild?.(child.id);
                      })
                      .catch((reason: Error) => setError(reason.message));
                  })
                : null}
              {isDatabase ? null : item(BookOpen, "Chế độ đọc", () => setReading(true))}
              {isDatabase ? null : item(Stamp, "Duyệt tài liệu", () => setApproving(true))}
              {item(History, "Lịch sử", () => setHistory(true))}
              {canEdit
                ? item(LayoutTemplate, "Đánh dấu làm mẫu", () => {
                    api
                      .markTemplate(page, true)
                      .then((result) => setNote(`Đã đánh dấu ${result.marked} trang làm mẫu.`))
                      .catch((reason: Error) => setError(reason.message));
                  })
                : null}
              {canEdit ? item(Save, "Lưu ngay", () => void flush()) : null}
              <hr />
              {item(ArrowDownToLine, "Xuất Markdown", () => void download("markdown"))}
              {item(ArrowDownToLine, "Xuất HTML", () => void download("html"))}
              {item(ArrowDownToLine, "Xuất PDF", () => void download("pdf"))}
            </div>
          ) : null}
        </div>
      </div>
      <div className="vn-note">
        <h1 className="vn-note-title">
          {/* Ô nhiều dòng tự giãn: tên dài xuống dòng như Notion thay vì bị cắt; Enter vẫn là xong. */}
          <textarea
            ref={titleRef}
            className="vn-title-input"
            aria-label="Tiêu đề trang"
            rows={1}
            value={draftTitle}
            readOnly={!canEdit}
            placeholder="Đặt tên cho trang…"
            onChange={(event) => setDraftTitle(event.target.value.replace(/\n/g, " "))}
            onBlur={commitTitle}
            onKeyDown={(event) => {
              if (event.key === "Enter" && !event.nativeEvent.isComposing) {
                event.preventDefault();
                (event.target as HTMLTextAreaElement).blur();
              }
            }}
          />
        </h1>
        {role !== null && !canWrite ? (
          <p className="vn-readonly-note">
            {role === "commenter"
                ? "Bạn có quyền nhận xét trên trang này."
                : "Bạn chỉ có quyền xem trang này."}
          </p>
        ) : null}
        {offline && canWrite ? (
          <p className="vn-readonly-note" role="status">
            Đang ngoại tuyến: bạn vẫn sửa được chữ của trang; bản sửa lưu trên máy và tự đồng bộ khi có mạng. Các thao tác khác tạm khoá.
          </p>
        ) : null}
        {waiting?.conflict ? (
          <p className="vn-banner vn-offline" role="alert">
            <span>
              Trang này đã được sửa ở nơi khác trong lúc bạn ngoại tuyến. Bản của bạn vẫn còn trên máy; chọn bản muốn giữ.
            </span>
            <button type="button" onClick={() => void settle("mine")}>
              Giữ bản của tôi
            </button>
            <button type="button" onClick={() => void settle("server")}>
              Dùng bản máy chủ
            </button>
          </p>
        ) : null}
        {error ? <p className="vn-error vn-readonly-note">{error}</p> : null}
        {note ? (
          <p className="vn-notice vn-readonly-note" role="status">
            <span>{note}</span>{" "}
            <button type="button" onClick={() => setNote(null)}>
              Đóng
            </button>
          </p>
        ) : null}
      <div className="vn-editor-shell">
        {isDatabase ? null : <EditorSurface
            editor={editor}
            className="vn-editor"
            editable={canWrite && !reading}
            onOpenPage={onOpen}
            mentions={
              canWrite
                ? {
                    people: (query) => api.mentionCandidates(page, query),
                    pages,
                    current: page,
                    onMention: (user) => void api.mentionInPage(page, user).catch(() => undefined),
                    onLink: (target) => void api.createLink(page, target).catch(() => undefined),
                  }
                : undefined
            }
          />}
      </div>
      {isDatabase ? <DatabaseView table={page} workspace={workspace} canEdit={canEdit} onOpen={onOpen} databases={pages.filter((p) => p.is_database)} /> : null}
      {/* Tô nền các đoạn đang có nhận xét mở — bằng CSS sinh từ danh sách, không sửa DOM của
          trình soạn thảo (ProseMirror ghi đè thay đổi nó không biết). */}
      <style>
        {openComments
          .filter((comment) => comment.block_id !== null)
          .map(
            (comment) =>
              `.vn-editor [data-id="${comment.block_id}"] > .bn-block > .bn-block-content { background: var(--vn-tint-yellow); border-radius: 4px; }`,
          )
          .join("\n")}
        {flash !== null
          ? `\n.vn-editor [data-id="${flash}"] > .bn-block > .bn-block-content { animation: vn-flash 3.2s ease-out; border-radius: 4px; }`
          : ""}
      </style>
      <LinksPanel page={page} pages={pages} onOpen={onOpen} canEdit={canEdit} />
      </div>
      {approving ? (
        <ApprovalPanel
          page={page}
          workspace={workspace}
          canEdit={canEdit}
          onClose={() => setApproving(false)}
          onChanged={refreshApproval}
        />
      ) : null}
      {assistant ? (
        <AssistantPanel
          page={page}
          blocks={saved.current}
          onClose={() => setAssistant(false)}
          onApplied={(message, edit) => {
            setAssistant(false);
            setNote(message);
            setLastEdit(edit);
            void reloadBlocks();
          }}
        />
      ) : null}
      {importing ? (
        <ImportPanel
          page={page}
          onClose={() => setImporting(false)}
          onFinished={(message) => {
            setImporting(false);
            setNote(message);
            onImported?.();
          }}
        />
      ) : null}
      {commenting && role !== null ? (
        <CommentsPanel
          page={page}
          canComment={role !== "viewer"}
          currentAnchor={currentAnchor}
          focus={focusComment}
          onClose={() => setCommenting(false)}
          onChanged={setOpenComments}
        />
      ) : null}
      {sharing ? (
        <SharePanel
          page={page}
          workspace={workspace}
          workspaceName={workspaceName}
          title={draftTitle || title}
          onClose={() => setSharing(false)}
          onChanged={(message) => {
            setNote(message);
            // Đổi quyền chung có thể chuyển trang giữa "Không gian chung" và "Riêng tư": cây đọc lại.
            onRenamed?.();
          }}
        />
      ) : null}
      {history ? (
        <HistoryPanel
          page={page}
          canRestore={canEdit}
          onClose={() => setHistory(false)}
          onRestored={(message) => {
            setHistory(false);
            setNote(message);
            // Nội dung trang vừa đổi dưới máy chủ, nên nạp lại thay vì tin vào bản trong tay.
            void reloadBlocks();
          }}
        />
      ) : null}
    </section>
  );
}
