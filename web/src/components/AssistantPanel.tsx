import { useState } from "react";

import { api, type AiOperation, type AiSuggestion } from "../api";
import type { ServerBlock } from "../editor/serialize";
import { ModelBadge, useModelStatus, waitingText } from "./modelStatus";
import { Panel } from "./Panel";

/**
 * Trợ lý viết trong trang: viết tiếp, tóm tắt, dịch.
 *
 * Hai điều màn hình này cố ý cho thấy, vì chúng là điểm người xem hay hỏi nhất:
 *
 * * **Xem trước rồi mới ghi.** Máy chủ trả về bản nháp và chưa đụng vào trang; chỉ khi bấm
 *   "Chèn vào trang" nội dung mới thành khối thật, và vẫn hoàn tác được ngay sau đó.
 * * **Đã gửi đi những gì.** Trước khi ra khỏi máy chủ, định danh được thay bằng chỗ giữ
 *   (CCCD, số điện thoại, mã số thuế…) rồi khôi phục lại ở đầu ra. Bản thực sự gửi đi được
 *   hiện nguyên văn ở đây để kiểm chứng, chứ không bắt ai tin lời.
 */

const OPERATIONS: Array<{ value: AiOperation; label: string; hint: string }> = [
  { value: "write", label: "Viết tiếp", hint: "Viết thêm nội dung nối theo phần đã chọn" },
  { value: "summarize", label: "Tóm tắt", hint: "Rút gọn phần đã chọn thành ý chính" },
  { value: "translate", label: "Dịch", hint: "Dịch phần đã chọn sang ngôn ngữ khác" },
];

export function AssistantPanel({
  page,
  blocks,
  onClose,
  onApplied,
}: {
  page: number;
  /** Các khối hiện có của trang, để chọn phần nào đưa cho mô hình. */
  blocks: ServerBlock[];
  onClose: () => void;
  /** `edit` là định danh lần chèn, dùng cho nút hoàn tác. */
  onApplied: (message: string, edit: number) => void;
}) {
  const [operation, setOperation] = useState<AiOperation>("summarize");
  const [language, setLanguage] = useState("en");
  const [chosen, setChosen] = useState<number[]>(() => blocks.map((block) => block.id));
  const [suggestion, setSuggestion] = useState<AiSuggestion | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [showPrompt, setShowPrompt] = useState(false);
  const model = useModelStatus();

  const ask = () => {
    setBusy(true);
    setError(null);
    api
      .suggest(page, operation, chosen, operation === "translate" ? language : undefined)
      .then(setSuggestion)
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  };

  const accept = () => {
    if (!suggestion) return;
    setBusy(true);
    api
      .acceptSuggestion(page, suggestion.id)
      .then((result) =>
        onApplied(
          `Đã chèn ${result.inserted_block_ids.length} khối vào trang. Hoàn tác được ở nút “Hoàn tác gợi ý”.`,
          result.edit_id,
        ),
      )
      .catch((reason: Error) => setError(reason.message))
      .finally(() => setBusy(false));
  };

  const reject = () => {
    if (!suggestion) {
      onClose();
      return;
    }
    api
      .rejectSuggestion(page, suggestion.id)
      .then(() => setSuggestion(null))
      .catch((reason: Error) => setError(reason.message));
  };

  const toggle = (id: number) =>
    setChosen((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );

  return (
    <Panel
      title="Trợ lý AI"
      onClose={onClose}
      wide
      footer={
        suggestion ? (
          <>
            <button type="button" onClick={reject}>
              Bỏ bản nháp
            </button>
            <button type="button" onClick={accept} disabled={busy}>
              {busy ? "Đang chèn…" : "Chèn vào trang"}
            </button>
          </>
        ) : (
          <button type="button" onClick={ask} disabled={busy || chosen.length === 0}>
            {busy ? "Đang viết…" : "Tạo bản nháp"}
          </button>
        )
      }
    >
      <ModelBadge status={model} />
      {busy && !suggestion ? <p className="vn-typing" role="status">{waitingText(model, "Đang viết")}</p> : null}
      {error ? <p className="vn-error">{error}</p> : null}

      {!suggestion ? (
        <>
          <fieldset className="vn-ops">
            <legend>Việc cần làm</legend>
            {OPERATIONS.map((item) => (
              <label key={item.value}>
                <input
                  type="radio"
                  name="vn-ai-op"
                  checked={operation === item.value}
                  onChange={() => setOperation(item.value)}
                />
                <span>
                  <strong>{item.label}</strong>
                  <small>{item.hint}</small>
                </span>
              </label>
            ))}
          </fieldset>

          {operation === "translate" ? (
            <label className="vn-field">
              <span>Dịch sang</span>
              <select value={language} onChange={(event) => setLanguage(event.target.value)}>
                <option value="en">Tiếng Anh</option>
                <option value="vi">Tiếng Việt</option>
                <option value="ja">Tiếng Nhật</option>
                <option value="zh">Tiếng Trung</option>
              </select>
            </label>
          ) : null}

          <h3>Phần đưa cho mô hình</h3>
          {blocks.length === 0 ? (
            <p className="vn-hint">Trang đang trống, chưa có gì để đưa cho mô hình.</p>
          ) : (
            <ul className="vn-ai-blocks">
              {blocks.map((block) => (
                <li key={block.id}>
                  <label>
                    <input
                      type="checkbox"
                      checked={chosen.includes(block.id)}
                      onChange={() => toggle(block.id)}
                    />
                    <span>{block.content || <em>(khối trống)</em>}</span>
                  </label>
                </li>
              ))}
            </ul>
          )}
        </>
      ) : (
        <>
          <h3>Bản nháp — trang chưa đổi</h3>
          <pre className="vn-ai-preview">{suggestion.preview}</pre>
          <p className="vn-hint">
            Đã gửi {suggestion.blocks_sent.length} khối
            {suggestion.blocks_skipped.length
              ? `, bỏ qua ${suggestion.blocks_skipped.length} khối bạn không có quyền xem`
              : ""}
            .
          </p>
          <button
            type="button"
            className="vn-link-button"
            onClick={() => setShowPrompt((shown) => !shown)}
          >
            {showPrompt ? "Ẩn" : "Xem"} phần thực sự gửi tới mô hình
          </button>
          {showPrompt ? (
            <>
              <p className="vn-hint">
                Định danh đã được thay bằng chỗ giữ trước khi rời máy chủ, và được khôi phục ở
                bản nháp phía trên.
              </p>
              <pre className="vn-ai-prompt">{suggestion.prompt_sent}</pre>
            </>
          ) : null}
        </>
      )}
    </Panel>
  );
}
