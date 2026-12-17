import { useCallback, useEffect, useRef, useState, type MutableRefObject } from "react";

import { storedToken } from "../api";
import type { VietNotionEditor } from "../editor/schema";
import type { ServerBlock } from "../editor/serialize";
import type { IdMap } from "../pageSync";
import { othersFrom, type Viewer } from "../presence";
import { EditorBridge } from "./bridge";
import { CollabSession, type CollabStatus } from "./session";

/** Giãn cách tối thiểu giữa hai lần báo con trỏ. */
const CURSOR_INTERVAL_MS = 60;

export interface Collab {
  session: CollabSession;
  bridge: EditorBridge;
}

/**
 * Nối trang đang mở vào kênh sửa chung: danh sách người đang xem, chữ gõ tới ngay, con trỏ của nhau.
 *
 * Thay cho `usePresence` (chỉ nghe): cùng kênh WebSocket, nhưng giờ cũng gửi chữ và con trỏ, và chỉ
 * gửi khi người dùng có quyền sửa.
 */
export function useCollab(options: {
  page: number;
  editor: VietNotionEditor;
  saved: MutableRefObject<ServerBlock[]>;
  known: MutableRefObject<IdMap>;
  applying: MutableRefObject<boolean>;
  /** Trang đã nạp xong, khung soạn thảo và bản đã lưu khớp nhau. */
  ready: MutableRefObject<boolean>;
  pull: () => void;
  /** Nối lại sau khi mất kết nối (không phải lần nối đầu tiên). */
  onResumed?: () => void;
}): { viewers: Viewer[]; status: CollabStatus; collab: MutableRefObject<Collab | null>; reconcile: () => void } {
  const { page, editor } = options;
  const [viewers, setViewers] = useState<Viewer[]>([]);
  const [status, setStatus] = useState<CollabStatus>("connecting");
  const collab = useRef<Collab | null>(null);
  const latest = useRef(options);
  latest.current = options;

  useEffect(() => {
    const token = storedToken();
    if (!token || typeof WebSocket === "undefined") return;
    setViewers([]);
    setStatus("connecting");
    // eslint-disable-next-line prefer-const
    let bridge: EditorBridge;
    const draw = () => bridge?.showRoster(session.positions);
    const session: CollabSession = new CollabSession(page, token, {
      onStatus: setStatus,
      onRoster: (users) => {
        setViewers(othersFrom(users, session.me));
        draw();
      },
      onRemote: () => {
        bridge?.reconcile();
        draw();
      },
      onLive: (first) => {
        bridge?.reconcile();
        draw();
        if (!first) latest.current.onResumed?.();
      },
    });
    bridge = new EditorBridge({
      editor,
      session,
      saved: options.saved,
      known: options.known,
      applying: options.applying,
      ready: () => latest.current.ready.current,
      pull: () => latest.current.pull(),
    });
    collab.current = { session, bridge };
    session.open();

    // Con trỏ: báo mỗi khi vùng chọn đổi, dồn lại để không gửi dày hơn vài chục lần một giây.
    let cursorTimer: number | undefined;
    let lastSent = 0;
    const sendCursor = () => {
      window.clearTimeout(cursorTimer);
      const wait = Math.max(0, lastSent + CURSOR_INTERVAL_MS - Date.now());
      cursorTimer = window.setTimeout(() => {
        lastSent = Date.now();
        bridge.sendCursor();
      }, wait);
    };
    const offSelection = editor.onSelectionChange(sendCursor);

    // Bộ gõ đang ghép chữ: báo máy chủ giữ chữ người khác lại, hết ghép thì đối chiếu rồi báo xong.
    const inEditor = (event: Event) => {
      const dom = editor.prosemirrorView?.dom;
      return !!dom && event.target instanceof Node && dom.contains(event.target);
    };
    const start = (event: Event) => inEditor(event) && session.setComposing(true);
    const end = (event: Event) => {
      if (!inEditor(event)) return;
      // Chờ một nhịp để trình duyệt chốt chữ vừa ghép vào tài liệu rồi mới đối chiếu.
      window.setTimeout(() => {
        bridge.reconcile();
        session.setComposing(false);
        sendCursor();
      }, 60);
    };
    document.addEventListener("compositionstart", start, true);
    document.addEventListener("compositionend", end, true);
    const online = () => session.reconnectNow();
    window.addEventListener("online", online);
    window.addEventListener("vn-online", online);

    return () => {
      window.clearTimeout(cursorTimer);
      offSelection?.();
      document.removeEventListener("compositionstart", start, true);
      document.removeEventListener("compositionend", end, true);
      window.removeEventListener("online", online);
      window.removeEventListener("vn-online", online);
      collab.current = null;
      session.close();
      setViewers([]);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [page, editor]);

  const reconcile = useCallback(() => collab.current?.bridge.reconcile(), []);
  return { viewers, status, collab, reconcile };
}
