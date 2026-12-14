import { useEffect, useState } from "react";

import { api, type TemplateSummary } from "../api";
import { Panel } from "./Panel";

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

  useEffect(() => {
    let cancelled = false;
    api
      .templates(workspace)
      .then((list) => !cancelled && setTemplates(list))
      .catch((reason: Error) => !cancelled && setError(reason.message));
    return () => {
      cancelled = true;
    };
  }, [workspace]);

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
        <div className="vn-gallery">
          {templates.map((template) => {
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
                <span className="vn-gallery-cover" style={{ background: cover(name) }} aria-hidden="true">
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
      )}
    </Panel>
  );
}

/** Tách biểu tượng ở đầu tên mẫu ("📋 Biên bản họp") để vẽ lên ảnh bìa. */
function splitIcon(title: string): { icon: string; name: string } {
  const match = /^(\p{Extended_Pictographic}\uFE0F?)\s*(.*)$/u.exec(title.trim());
  return match ? { icon: match[1], name: match[2] } : { icon: "▦", name: title };
}

/** Màu bìa cố định theo tên, để cùng một mẫu luôn cùng một màu. */
function cover(name: string): string {
  const tints = [
    "var(--vn-tint-blue)",
    "var(--vn-tint-purple)",
    "var(--vn-tint-green)",
    "var(--vn-tint-yellow)",
    "var(--vn-tint-red)",
    "var(--vn-tint-gray)",
  ];
  let hash = 0;
  for (const char of name) hash = (hash * 31 + char.codePointAt(0)!) >>> 0;
  return tints[hash % tints.length];
}

/** Mô tả là một dòng Markdown nhẹ: bỏ dấu đầu dòng và dấu nhấn mạnh, cắt cho vừa thẻ. */
function plain(text: string | null | undefined): string {
  if (!text) return "";
  const clean = text.replace(/^(#+|[-*>]|\d+\.)\s*/, "").replace(/[*_`]/g, "").trim();
  return clean.length > 110 ? `${clean.slice(0, 107)}…` : clean;
}
