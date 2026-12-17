import * as Y from "yjs";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { CollabSession } from "./session";

/**
 * Hai máy khách thật (Yjs) nói chuyện qua một "máy chủ" giả giữ một tài liệu Yjs: đủ để kiểm gộp
 * chữ, mất mạng nối lại, quyền chỉ xem và đổi đời tài liệu mà không cần Rust.
 */

class Hub {
  doc = new Y.Doc();
  epoch = "e1";
  sockets: FakeSocket[] = [];
  text() {
    return this.doc.getText("body").toString();
  }
}
let hub: Hub;

class FakeSocket {
  readyState = 1;
  onmessage: ((event: { data: string }) => void) | null = null;
  onclose: ((event: { code: number }) => void) | null = null;
  sent: Array<{ type: string }> = [];
  role = "editor";
  constructor(readonly url: string) {
    hub.sockets.push(this);
    queueMicrotask(() =>
      this.push({ type: "sync", user_id: 1, role: this.role, epoch: hub.epoch, update: b64(Y.encodeStateAsUpdate(hub.doc)) }),
    );
  }
  push(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) });
  }
  send(raw: string) {
    const message = JSON.parse(raw);
    this.sent.push(message);
    if (message.type === "update") {
      Y.applyUpdate(hub.doc, unb64(message.update));
      for (const other of hub.sockets) {
        if (other !== this && other.readyState === 1) other.push({ type: "update", author: 9, update: message.update });
      }
    }
  }
  close() {
    this.readyState = 3;
    this.onclose?.({ code: 1006 });
  }
}
const b64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes));
const unb64 = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

beforeEach(() => {
  hub = new Hub();
  hub.doc.getText("body").insert(0, "Đoạn một\nĐoạn hai");
  vi.stubGlobal("WebSocket", FakeSocket);
});
afterEach(() => vi.unstubAllGlobals());

it("hai người gõ cùng một đoạn không mất chữ", async () => {
  const a = new CollabSession(1, "t");
  const b = new CollabSession(1, "t");
  a.open();
  b.open();
  await tick();
  a.edit({ index: 0, remove: 0, insert: "A:" });
  b.edit({ index: b.content.length, remove: 0, insert: ":B" });
  await tick();
  expect(a.content).toBe(b.content);
  expect(a.content).toBe("A:Đoạn một\nĐoạn hai:B");
  expect(hub.text()).toBe(a.content);
});

it("mất mạng rồi nối lại: chữ gõ lúc mất kết nối gộp vào, không nhân đôi", async () => {
  const a = new CollabSession(1, "t");
  a.open();
  await tick();
  hub.sockets[0].close();
  a.edit({ index: 0, remove: 0, insert: "[offline] " });
  hub.doc.getText("body").insert(hub.text().length, " [server]");
  a.reconnectNow();
  await tick();
  expect(hub.text()).toBe("[offline] Đoạn một\nĐoạn hai [server]");
  expect(a.content).toBe(hub.text());
  // Nối lại lần nữa không đổi gì (update của CRDT lũy đẳng).
  hub.sockets[hub.sockets.length - 1].close();
  a.reconnectNow();
  await tick();
  expect(hub.text()).toBe("[offline] Đoạn một\nĐoạn hai [server]");
});

it("quyền chỉ xem không bao giờ gửi update", async () => {
  vi.stubGlobal(
    "WebSocket",
    class extends FakeSocket {
      role = "viewer";
    },
  );
  const viewer = new CollabSession(1, "t");
  viewer.open();
  await tick();
  expect(viewer.canSend).toBe(false);
  hub.doc.getText("body").insert(0, "x");
  // Người khác gõ thì người xem thấy ngay.
  hub.sockets[0].push({ type: "update", author: 2, update: b64(Y.encodeStateAsUpdate(hub.doc)) });
  expect(viewer.content.startsWith("x")).toBe(true);
  viewer.edit({ index: 0, remove: 0, insert: "ĐỔI" });
  hub.sockets[0].close();
  viewer.reconnectNow();
  await tick();
  expect(hub.sockets.flatMap((s) => s.sent).filter((m) => m.type === "update")).toHaveLength(0);
  expect(hub.text()).not.toContain("ĐỔI");
});

it("máy chủ sang đời tài liệu mới: bỏ bản cũ, gộp 3 bên, không nhân đôi", async () => {
  const a = new CollabSession(1, "t");
  a.open();
  await tick();
  hub.sockets[0].close();
  a.edit({ index: 0, remove: 0, insert: "[mình] " });
  // Máy chủ dựng lại tài liệu từ các khối: cùng chữ nhưng mã ký tự hoàn toàn mới.
  hub.doc = new Y.Doc();
  hub.doc.getText("body").insert(0, "Đoạn một\nĐoạn hai\nĐoạn ba");
  hub.epoch = "e2";
  a.reconnectNow();
  await tick();
  expect(hub.text()).toBe("[mình] Đoạn một\nĐoạn hai\nĐoạn ba");
  expect(a.content).toBe(hub.text());
});
