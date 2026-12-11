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
    <Panel title="Tạo trang từ mẫu" onClose={onClose}>
      {error ? <p className="vn-error">{error}</p> : null}
      {templates === null ? (
        <p className="vn-hint">Đang lấy danh sách mẫu…</p>
      ) : templates.length === 0 ? (
        <p className="vn-hint">
          Không gian này chưa có mẫu nào. Mở một trang rồi bấm “Đánh dấu làm mẫu” để biến cả cây
          trang đó thành mẫu.
        </p>
      ) : (
        <ul className="vn-pick">
          {templates.map((template) => (
            <li key={template.id}>
              <button
                type="button"
                disabled={busy !== null}
                onClick={() => create(template)}
              >
                <span className="vn-pick-title">{template.title}</span>
                <span className="vn-pick-hint">
                  {busy === template.id ? "Đang tạo…" : "Tạo trang từ mẫu này"}
                </span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
