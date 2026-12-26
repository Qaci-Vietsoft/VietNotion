import { useCallback, useEffect, useMemo, useState } from "react";

import { api, type TemplateSummary } from "../api";
import { foldForMatch } from "../editor/vietnamese";
import { Panel } from "./Panel";

const ALL = "Tất cả";
const MINE = "Của tôi";
/** Thứ tự nhóm trong thư viện mẫu. */
const FROM_NOTION = "Từ Notion";
/** Nhóm dùng hằng ngày đứng trước, nhóm nghề nghiệp sau; mở ra là "Tất cả". */
const ORDER = ["Cuộc sống", "Học tập", "Công việc", "Dự án", MINE, FROM_NOTION, "Thiết kế", "Làm tự do", "Kỹ thuật & Sản phẩm", "Marketing & Bán hàng", "Nhân sự"];

/**
 * Chọn một mẫu rồi tạo trang mới từ nó.
 *
 * Danh sách mẫu do máy chủ trả về, và không gian chưa có mẫu nào thì máy chủ tự dựng sẵn bộ
 * mẫu cho sinh viên, nên hộp này không bao giờ trống ở một không gian mới.
 */
export function TemplatePicker({
  workspace,
  onClose,
  onCreated,
}: {
  workspace: number;
  onClose: () => void;
  onCreated: (page: number, message: string) => void;
}) {
  const [templates, setTemplates] = useState<TemplateSummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<number | null>(null);
  const [chosen, setCategory] = useState<string>(ALL);
  const [query, setQuery] = useState("");
  const [adding, setAdding] = useState(false);
  const [note, setNote] = useState<string | null>(null);

  const load = useCallback(
    () => api.templates(workspace).then(setTemplates).catch((reason: Error) => setError(reason.message)),
    [workspace],
  );
  useEffect(() => {
    void load();
  }, [load]);

  const addStarters = () => {
    setAdding(true);
    setError(null);
    api
      .addStarterTemplates(workspace)
      .then(async (result) => {
        setNote(result.added ? `Đã thêm ${result.added} mẫu có sẵn.` : "Bạn đã có đủ các mẫu có sẵn.");
        await load();
      })
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setAdding(false));
  };

  // Nhóm theo thứ tự cố định, nhóm lạ (do người dùng tự đặt) và mẫu không nhóm xếp cuối là "Của tôi".
  const groupOf = (template: TemplateSummary) => template.category || MINE;
  const groups = useMemo(() => {
    const present = new Set((templates ?? []).map(groupOf));
    return [...ORDER.filter((name) => present.has(name)), ...[...present].filter((name) => !ORDER.includes(name))];
  }, [templates]);
  // Nhóm đã chọn không còn mẫu nào (ví dụ vừa xoá mẫu cuối cùng của nhóm): về "Tất cả".
  const category = chosen === ALL || groups.includes(chosen) ? chosen : ALL;
  const shown = useMemo(() => {
    const wanted = foldForMatch(query);
    return (templates ?? []).filter(
      (template) =>
        (category === ALL || groupOf(template) === category) &&
        (wanted === "" || foldForMatch(template.title).includes(wanted) || foldForMatch(template.description ?? "").includes(wanted)),
    );
  }, [templates, category, query]);

  const create = (template: TemplateSummary) => {
    setBusy(template.id);
    setError(null);
    api
      .instantiateTemplate(template.id)
      .then((result) => onCreated(result.page, result.message))
      .catch((reason: Error) => {
        setError(reason.message);
        setBusy(null);
      });
  };

  return (
    <Panel title="Thư viện mẫu" onClose={onClose} wide>
      {error ? <p className="vn-error">{error}</p> : null}
      {templates === null ? (
        <p className="vn-hint">Đang lấy danh sách mẫu…</p>
      ) : templates.length === 0 ? (
        <p className="vn-hint">
          Không gian này chưa có mẫu nào. Mở một trang rồi chọn “Đánh dấu làm mẫu” trong menu ⋯
          để biến cả cây trang đó thành mẫu.
        </p>
      ) : (
        <>
        <div className="vn-template-tools">
          <input
            type="search"
            aria-label="Tìm mẫu"
            placeholder="Tìm mẫu (gõ không dấu cũng được)"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <div className="vn-template-chips" role="tablist" aria-label="Nhóm mẫu">
            {[ALL, ...groups].map((name) => (
              <button key={name} type="button" role="tab" aria-selected={category === name} onClick={() => setCategory(name)}>
                {name}
                <span className="vn-hint"> {name === ALL ? templates.length : templates.filter((t) => groupOf(t) === name).length}</span>
              </button>
            ))}
          </div>
        </div>
        {shown.length === 0 ? <p className="vn-hint">Không có mẫu nào khớp.</p> : null}
        <div className="vn-gallery">
          {shown.map((template) => {
            const { icon, name } = splitIcon(template.title);
            return (
              <button
                key={template.id}
                type="button"
                className="vn-gallery-card"
                disabled={busy !== null}
                aria-label={`Tạo trang từ mẫu ${name}`}
                onClick={() => create(template)}
              >
                <span className="vn-gallery-cover" style={{ background: cover(template.title) }} aria-hidden="true">
                  {icon}
                </span>
                <span className="vn-gallery-text">
                  <strong>{name}</strong>
                  <span>
                    {busy === template.id
                      ? "Đang tạo…"
                      : plain(template.description) ||
                        (template.children ? `Gồm ${template.children} trang con` : "Tạo trang từ mẫu này")}
                  </span>
                </span>
              </button>
            );
          })}
        </div>
        <NotionImport
          workspace={workspace}
          onImported={async () => {
            await load();
            setCategory(FROM_NOTION);
            setQuery("");
          }}
        />
        <p className="vn-template-foot">
          {note ? <span role="status">{note} </span> : null}
          <button type="button" disabled={adding} onClick={addStarters}>
            ＋ Thêm các mẫu có sẵn
          </button>
          <span className="vn-hint"> Chỉ thêm mẫu còn thiếu, không ghi đè mẫu bạn đã sửa.</span>
        </p>
        </>
      )}
    </Panel>
  );
}

/** Tách biểu tượng ở đầu tên mẫu ("📋 Biên bản họp") để vẽ lên ảnh bìa. */
function splitIcon(title: string): { icon: string; name: string } {
  // Cả cụm biểu tượng ghép (🧑‍🏫 = người + ZWJ + trường), không cắt đôi ở ký tự nối.
  const match = /^(\p{Extended_Pictographic}\uFE0F?(?:\u200D\p{Extended_Pictographic}\uFE0F?)*)\s*(.*)$/u.exec(title.trim());
  return match ? { icon: match[1], name: match[2] } : { icon: "▦", name: title };
}

/** Màu bìa theo từng mẫu (như thẻ app trong Store): cùng tên thì luôn cùng màu. */
function cover(group: string): string {
  // Tám màu bìa nhạt như thẻ app trong Store của V-Launcher (không dùng màu trạng thái).
  const tints = Array.from({ length: 8 }, (_, index) => `var(--vn-cover-${index + 1})`);
  let hash = 0;
  for (const char of group) hash = (hash * 31 + char.codePointAt(0)!) >>> 0;
  return tints[hash % tints.length];
}

/** Mô tả là một dòng Markdown nhẹ: bỏ dấu đầu dòng và dấu nhấn mạnh, cắt cho vừa thẻ. */
function plain(text: string | null | undefined): string {
  if (!text) return "";
  const clean = text
    .replace(/^(#+|[-*>]|\d+\.)\s*/, "")
    // Chỗ điền sẵn của mẫu ({{ngay}}, {{nguoitao}}) chỉ có nghĩa khi tạo trang, không để lộ ở thẻ.
    .replace(/\{\{\s*ngay\s*\}\}/g, "hôm nay")
    .replace(/\{\{\s*nguoitao\s*\}\}/g, "bạn")
    .replace(/\{\{[^}]*\}\}/g, "…")
    .replace(/[*_`]/g, "")
    .trim();
  return clean.length > 110 ? `${clean.slice(0, 107)}…` : clean;
}

/**
 * Nhập mẫu Notion bằng link: người dùng chọn mẫu trên thư viện của Notion (mở ở tab khác), dán
 * link vào đây, máy chủ kéo nội dung về thành một mẫu trong nhóm "Từ Notion".
 */
function NotionImport({ workspace, onImported }: { workspace: number; onImported: () => Promise<void> }) {
  const [url, setUrl] = useState("");
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<{ title: string; summary: string; skipped: string[] } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const submit = () => {
    const link = url.trim();
    if (!link) return;
    setBusy(true);
    setError(null);
    setResult(null);
    api
      .importNotionTemplate(workspace, link)
      .then(async (imported) => {
        const parts = [`${imported.pages} trang`];
        if (imported.databases) parts.push(`${imported.databases} bảng dữ liệu`);
        setResult({ title: imported.title, summary: parts.join(", "), skipped: imported.skipped });
        setUrl("");
        await onImported();
      })
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  };

  return (
    <section className="vn-notion-import" aria-label="Nhập mẫu từ Notion">
      <form
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <label htmlFor="vn-notion-url">Nhập mẫu từ Notion</label>
        <div className="vn-notion-import-row">
          <input
            id="vn-notion-url"
            type="url"
            inputMode="url"
            placeholder="Dán link mẫu, ví dụ https://www.notion.com/templates/…"
            value={url}
            disabled={busy}
            onChange={(event) => setUrl(event.target.value)}
          />
          <button type="submit" className="vn-primary" disabled={busy || !url.trim()}>
            {busy ? "Đang kéo về…" : "Nhập"}
          </button>
        </div>
      </form>
      <p className="vn-hint">
        Chọn mẫu ở{" "}
        <a href="https://www.notion.com/templates" target="_blank" rel="noreferrer noopener">
          thư viện mẫu của Notion
        </a>{" "}
        rồi dán link vào đây. Dùng được link trang mẫu (notion.com/templates/…) hoặc trang Notion đã bật chia sẻ công
        khai (…notion.site/…). Mẫu trả phí không nhập được.
      </p>
      {error ? <p className="vn-error" role="alert">{error}</p> : null}
      {result ? (
        <div role="status" className="vn-notion-import-result">
          <p>
            Đã nhập “{result.title}” ({result.summary}) vào nhóm “{FROM_NOTION}”. Bấm vào mẫu bên dưới để tạo trang.
          </p>
          {result.skipped.length ? (
            <details>
              <summary>{result.skipped.length} phần chưa chuyển được</summary>
              <ul>
                {result.skipped.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            </details>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}

