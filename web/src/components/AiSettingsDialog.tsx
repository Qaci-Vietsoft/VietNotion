import { useState } from "react";

import { MODELS, saveAiChoice, storedAiChoice, VENDORS, type AiChoice, type AiVendor } from "../aiSettings";
import { Eye, Icon, Sparkles } from "./icons";
import { Panel } from "./Panel";

const OTHER = "__khac__";

/**
 * Hộp "Trợ lý AI": chọn dịch vụ (mô hình mặc định của VietNotion, hoặc Claude / OpenAI / Gemini bằng
 * khoá API của chính người dùng) và mô hình. Theo thiết kế khung Trợ lý AI của VietPDF.
 */
export function AiSettingsDialog({ onClose }: { onClose: () => void }) {
  const initial = storedAiChoice();
  const [vendor, setVendor] = useState<AiVendor>(initial.vendor);
  const [key, setKey] = useState(initial.key);
  const [shown, setShown] = useState(false);
  const presets = vendor === "default" ? [] : MODELS[vendor];
  const [model, setModel] = useState(initial.model || presets[0] || "");
  const custom = vendor !== "default" && !presets.includes(model);
  const [error, setError] = useState<string | null>(null);

  function pick(next: AiVendor) {
    setVendor(next);
    setError(null);
    if (next !== "default") {
      const list = MODELS[next];
      // Đổi dịch vụ thì đổi luôn mô hình về gợi ý đầu của dịch vụ đó; khoá cũ không dùng được cho dịch vụ khác.
      if (next !== initial.vendor || !initial.model) setModel(list[0]);
      else setModel(initial.model);
      setKey(next === initial.vendor ? initial.key : "");
    }
  }

  function save() {
    if (vendor !== "default") {
      if (key.trim().length < 10) return setError("Nhập khoá API của dịch vụ đã chọn.");
      if (!/^[A-Za-z0-9._:-]{1,100}$/.test(model.trim())) return setError("Tên mô hình chỉ gồm chữ, số và . - _ :");
    }
    const choice: AiChoice = vendor === "default" ? { vendor, model: "", key: "" } : { vendor, model: model.trim(), key: key.trim() };
    saveAiChoice(choice);
    onClose();
  }

  return (
    <Panel
      title="Trợ lý AI"
      onClose={onClose}
      footer={
        <>
          <button type="button" className="vn-btn" onClick={onClose}>
            Đóng
          </button>
          <button type="button" className="vn-btn vn-btn-primary" onClick={save}>
            Lưu
          </button>
        </>
      }
    >
      <div className="vn-ai-settings">
        <div className="vn-ai-settings-intro">
          <span className="vn-ai-settings-mark" aria-hidden="true">
            <Icon as={Sparkles} size={18} />
          </span>
          <p>Chọn dịch vụ AI cho Hỏi VietNotion và viết, tóm tắt, dịch trong trang.</p>
        </div>

        <fieldset className="vn-ai-vendors">
          <legend>Dịch vụ AI</legend>
          {VENDORS.map((item) => (
            <label key={item.id} className={`vn-ai-vendor${vendor === item.id ? " is-on" : ""}`}>
              <input type="radio" name="vn-ai-vendor" checked={vendor === item.id} onChange={() => pick(item.id)} />
              {item.label}
            </label>
          ))}
        </fieldset>

        {vendor === "default" ? (
          <p className="vn-ai-settings-hint">Dùng mô hình máy chủ VietNotion đang cấu hình, không cần khoá.</p>
        ) : (
          <div className="vn-ai-fields">
            <label className="vn-ai-field">
              <span>Khóa API</span>
              <span className="vn-ai-key">
                <input
                  type={shown ? "text" : "password"}
                  value={key}
                  autoComplete="off"
                  spellCheck={false}
                  placeholder={vendor === "anthropic" ? "sk-ant-…" : vendor === "openai" ? "sk-…" : "AIza…"}
                  onChange={(event) => setKey(event.target.value)}
                />
                <button
                  type="button"
                  className="vn-icon-button"
                  aria-label={shown ? "Ẩn khoá" : "Hiện khoá"}
                  aria-pressed={shown}
                  onClick={() => setShown((value) => !value)}
                >
                  <Icon as={Eye} />
                </button>
              </span>
              <small>Chỉ giữ trên máy này, trong phiên hiện tại.</small>
            </label>
            <label className="vn-ai-field">
              <span>Mô hình</span>
              <select value={custom ? OTHER : model} onChange={(event) => setModel(event.target.value === OTHER ? "" : event.target.value)}>
                {presets.map((name) => (
                  <option key={name} value={name}>
                    {name}
                  </option>
                ))}
                <option value={OTHER}>Khác…</option>
              </select>
              {custom ? (
                <input
                  className="vn-ai-custom-model"
                  value={model}
                  placeholder="Tên mô hình"
                  aria-label="Tên mô hình khác"
                  onChange={(event) => setModel(event.target.value)}
                />
              ) : null}
              <small>Theo dịch vụ đã chọn.</small>
            </label>
          </div>
        )}

        {vendor !== "default" ? (
          <p className="vn-ai-settings-note">
            VietNotion che số căn cước, số điện thoại, mã số thuế… rồi mới gửi câu hỏi và đoạn tài liệu liên quan tới dịch
            vụ bạn chọn. Chi phí tính vào tài khoản của khoá này.
          </p>
        ) : null}
        {error ? (
          <p className="vn-error" role="alert">
            {error}
          </p>
        ) : null}
      </div>
    </Panel>
  );
}
