/** Mảnh ghép còn thiếu của jsdom mà ProseMirror và việc kéo thả cần tới. */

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
