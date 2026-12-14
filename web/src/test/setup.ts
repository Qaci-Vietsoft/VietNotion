/**
 * Mảnh ghép còn thiếu của jsdom mà ProseMirror, BlockNote và việc kéo thả cần tới.
 *
 * Mỗi mảnh ở đây chỉ lấp một API mà jsdom không có, **không** thay hành vi nào của thư viện.
 * Phần toạ độ cho kéo thả nằm riêng ở `layoutStub.ts`, vì nó chỉ dựng khi bài kiểm cần.
 */

const emptyRect = (): DOMRect => {
  const rect = { top: 0, bottom: 0, left: 0, right: 0, width: 0, height: 0, x: 0, y: 0 };
  return { ...rect, toJSON: () => ({ ...rect }) } as DOMRect;
};

// jsdom không có khung chữ nhật cho `Range` hay cho text node, mà `coordsAtPos` của ProseMirror
// hỏi tới mỗi lần cuộn theo con trỏ. Trả rỗng là đủ: bài kiểm không khẳng định gì về toạ độ con
// trỏ, và việc kéo thả lấy toạ độ từ `layoutStub.ts` chứ không từ đây.
for (const proto of [globalThis.Range?.prototype, globalThis.CharacterData?.prototype]) {
  if (!proto) continue;
  const target = proto as unknown as {
    getClientRects?: () => DOMRect[];
    getBoundingClientRect?: () => DOMRect;
  };
  if (typeof target.getClientRects !== "function") target.getClientRects = () => [];
  if (typeof target.getBoundingClientRect !== "function") {
    target.getBoundingClientRect = emptyRect;
  }
}

// jsdom không có `ClipboardEvent`; bộ xử lý dán của BlockNote nhận nó theo kiểu.
if (typeof globalThis.ClipboardEvent === "undefined") {
  class FakeClipboardEvent extends Event {
    readonly clipboardData: DataTransfer | null;
    constructor(type: string, init?: { clipboardData?: DataTransfer | null } & EventInit) {
      super(type, init);
      this.clipboardData = init?.clipboardData ?? null;
    }
  }
  Object.defineProperty(globalThis, "ClipboardEvent", { value: FakeClipboardEvent });
}

if (typeof globalThis.DataTransfer === "undefined") {
  class FakeDataTransfer {
    dropEffect = "none";
    effectAllowed = "all";
    private store = new Map<string, string>();
    readonly files: File[] = [];
    get types(): string[] {
      return [...this.store.keys()];
    }
    setData(format: string, data: string) {
      this.store.set(format, data);
    }
    getData(format: string): string {
      return this.store.get(format) ?? "";
    }
    clearData() {
      this.store.clear();
    }
    setDragImage() {
      /* không cần trong môi trường kiểm */
    }
  }
  Object.defineProperty(globalThis, "DataTransfer", { value: FakeDataTransfer });
}

// jsdom trả khung chữ nhật thiếu `toJSON`, mà BlockNote gọi tới khi đặt danh sách lệnh.
for (const proto of [globalThis.Element?.prototype, globalThis.Range?.prototype]) {
  if (!proto) continue;
  const original = proto.getBoundingClientRect;
  if (typeof original !== "function") continue;
  Object.defineProperty(proto, "getBoundingClientRect", {
    configurable: true,
    writable: true,
    value: function patched(this: Element | Range): DOMRect {
      const rect = original.call(this) as DOMRect;
      if (typeof rect?.toJSON === "function") return rect;
      return Object.assign(Object.create(null) as DOMRect, rect, {
        toJSON: () => ({ ...rect }),
      });
    },
  });
}

// Mantine (bộ phận giao diện của BlockNote) hỏi chế độ màu của hệ thống ngay khi dựng.
if (typeof window !== "undefined" && typeof window.matchMedia !== "function") {
  Object.defineProperty(window, "matchMedia", {
    configurable: true,
    value: (query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: () => {},
      removeListener: () => {},
      addEventListener: () => {},
      removeEventListener: () => {},
      dispatchEvent: () => false,
    }),
  });
}

if (typeof globalThis.requestAnimationFrame === "undefined") {
  Object.defineProperty(globalThis, "requestAnimationFrame", {
    value: (callback: FrameRequestCallback) =>
      setTimeout(() => callback(Date.now()), 0) as unknown as number,
  });
  Object.defineProperty(globalThis, "cancelAnimationFrame", {
    value: (handle: number) => clearTimeout(handle),
  });
}

// jsdom không có hệ thống dàn trang, nên không có API điểm → phần tử. ProseMirror
// (bộ con trỏ thả) gọi tới nó khi kéo; trả `null` là đúng ngữ nghĩa "không có gì ở đó".
if (typeof Document.prototype.elementFromPoint !== "function") {
  Object.defineProperty(Document.prototype, "elementFromPoint", {
    configurable: true,
    value: () => null,
  });
}

// jsdom không hiện thực `scrollIntoView`. Ghi lại lời gọi để bài kiểm khẳng định danh sách
// lệnh có kéo mục đang chọn vào tầm nhìn — thiếu việc đó thì bấm mũi tên trông như vô tác dụng.
export const scrolledIntoView: Element[] = [];
Element.prototype.scrollIntoView = function scrollIntoView(this: Element) {
  scrolledIntoView.push(this);
};
