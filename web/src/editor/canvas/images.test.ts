import { describe, expect, it } from "vitest";

import { imageIds, parseFiles, withoutUnsavedImages } from "./images";

const ID = "3f2b8c1e-5a4d-4e7f-9b21-0c6d8e1a2b3c";

describe("ảnh trong bảng vẽ", () => {
  it("chỉ nhận tham chiếu tệp đính kèm của chính máy chủ", () => {
    const files = parseFiles(JSON.stringify({ a: `/api/attachments/${ID}`, b: "https://evil.example/x.png", c: "data:image/png;base64,AAAA", d: 5 }));
    expect(files).toEqual({ a: `/api/attachments/${ID}` });
    expect(parseFiles("không phải json")).toEqual({});
    expect(parseFiles("[1]")).toEqual({});
  });

  it("bỏ phần tử ảnh chưa có tham chiếu, giữ phần còn lại", () => {
    const els = [{ type: "rectangle" }, { type: "image", fileId: "a" }, { type: "image", fileId: "z" }];
    expect(withoutUnsavedImages(els, { a: `/api/attachments/${ID}` })).toEqual([els[0], els[1]]);
    expect(imageIds([{ type: "image", fileId: "a" }, { type: "image", fileId: "b", isDeleted: true }])).toEqual(["a"]);
  });
});
