import { useEffect, useRef, useState } from "react";

import { storedToken } from "./api";

/**
 * "Ai đang xem trang này" (NOT-11.1, WBS S-5).
 *
 * Dùng lại kênh thời gian thực có sẵn của máy chủ (`/api/pages/:page/collab/ws`) nhưng **chỉ
 * nghe**: không bao giờ gửi `update`, nên kết nối này không ghi gì vào tài liệu CRDT hay
 * `page_blocks` (máy chủ chỉ lưu khi nhận `update`). Máy chủ phát lại danh sách người đang nối
 * mỗi khi có người vào hoặc ra, và tự ngắt khi người xem mất quyền.
 *
 * Trình duyệt không đặt được tiêu đề `Authorization` cho WebSocket, nên mã phiên đi theo tham
 * số `token` — máy chủ nhận đúng cách này (`collab/ws.rs` `Handshake`).
 */

export interface Viewer {
  user_id: number;
  name: string;
}

interface RosterEntry {
  user_id: number;
  name: string;
}

/** Người khác đang mở trang (bỏ chính mình, gộp nhiều tab của cùng một người). */
export function othersFrom(roster: RosterEntry[], me: number | null): Viewer[] {
  const seen = new Map<number, Viewer>();
  for (const entry of roster) {
    if (entry.user_id === me || seen.has(entry.user_id)) continue;
    seen.set(entry.user_id, { user_id: entry.user_id, name: entry.name.replace(/^dev:/, "") });
  }
  return [...seen.values()];
}

/**
 * Người đang xem trang, và báo `onRemoteEdit` mỗi khi **người khác** vừa lưu trang này (máy chủ
 * phát qua cùng kênh) — trình soạn thảo dùng để kéo bản mới về khi người dùng rảnh tay.
 */
export function usePresence(page: number, onRemoteEdit?: () => void): Viewer[] {
  const [viewers, setViewers] = useState<Viewer[]>([]);
  const remoteEdit = useRef(onRemoteEdit);
  remoteEdit.current = onRemoteEdit;

  useEffect(() => {
    const token = storedToken();
    if (!token || typeof WebSocket === "undefined") return;
    let me: number | null = null;
    let socket: WebSocket | null = null;
    let retry: number | undefined;
    let attempts = 0;
    let stopped = false;

    const open = () => {
      const scheme = window.location.protocol === "https:" ? "wss" : "ws";
      socket = new WebSocket(
        `${scheme}://${window.location.host}/api/pages/${page}/collab/ws?token=${encodeURIComponent(token)}`,
      );
      socket.onmessage = (event) => {
        let message: { type?: string; user_id?: number; users?: RosterEntry[]; author?: number };
        try {
          message = JSON.parse(String(event.data));
        } catch {
          return;
        }
        if (message.type === "sync" && typeof message.user_id === "number") {
          me = message.user_id;
          attempts = 0;
        } else if (message.type === "presence" && Array.isArray(message.users)) {
          setViewers(othersFrom(message.users, me));
        } else if (message.type === "update" && message.author !== me) {
          remoteEdit.current?.();
        }
      };
      socket.onclose = (event) => {
        setViewers([]);
        // 4403 = mất quyền xem: không nối lại. Lỗi mạng thì thử lại thưa dần, tối đa 5 lần.
        if (stopped || event.code === 4403 || attempts >= 5) return;
        attempts += 1;
        retry = window.setTimeout(open, 2000 * attempts);
      };
    };
    open();

    return () => {
      stopped = true;
      window.clearTimeout(retry);
      socket?.close();
    };
  }, [page]);

  return viewers;
}
