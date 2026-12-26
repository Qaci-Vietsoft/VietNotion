import { useEffect, useState } from "react";

import { ownKeyActive, useAiChoice, vendorShort } from "../aiSettings";
import { api, type AiStatus } from "../api";
import { AiSettingsDialog } from "./AiSettingsDialog";

/**
 * Trạng thái mô hình cho các khung AI. Mô hình chạy trên CPU ở một máy tự tắt khi không dùng, nên
 * mở khung là nạp sẵn luôn, rồi hỏi lại vài giây một lần cho tới khi sẵn sàng.
 */
export function useModelStatus(): AiStatus | null {
  const [status, setStatus] = useState<AiStatus | null>(null);
  const choice = useAiChoice();
  const own = ownKeyActive(choice);
  useEffect(() => {
    // Dùng khoá riêng: không cần nạp sẵn mô hình của máy chủ.
    if (own) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let tries = 0;
    const poll = () => {
      api
        .aiStatus()
        .then((next) => {
          if (stopped) return;
          setStatus(next);
          // Công cụ dòng lệnh chưa đăng nhập: hỏi lại thưa hơn, chờ người vận hành đăng nhập.
          const wait = next.cli ? 15000 : 4000;
          if (next.kind === "model" && !next.ready && tries++ < 60) timer = setTimeout(poll, wait);
        })
        .catch(() => undefined);
    };
    api
      .aiWarmup()
      .catch(() => undefined)
      .finally(() => !stopped && poll());
    return () => {
      stopped = true;
      if (timer) clearTimeout(timer);
    };
  }, [own]);
  if (own && choice.vendor !== "default") {
    return { kind: "model", model: choice.model, ready: true, own: choice.vendor };
  }
  return status;
}

/**
 * Trợ lý AI có dùng được không, để vỏ ứng dụng biết nên hiện lối vào AI hay không.
 *
 * Máy chủ chưa cấu hình dịch vụ AI (`kind: "none"`) và người dùng không dùng khoá riêng thì mọi câu
 * hỏi đều lỗi "Dịch vụ chưa được cấu hình": khi đó ẩn hẳn nút ✦, mục điều hướng và thẻ ở Trang chủ,
 * thay vì mời người dùng vào một chỗ chắc chắn báo lỗi. `null` khi chưa biết (đang hỏi máy chủ).
 * Chỉ hỏi một lần, không nạp sẵn mô hình (việc đó để khung AI làm khi được mở).
 */
export function useAiAvailable(): boolean | null {
  const choice = useAiChoice();
  const own = ownKeyActive(choice) && choice.vendor !== "default";
  const [kind, setKind] = useState<AiStatus["kind"] | null>(null);
  useEffect(() => {
    if (own) return;
    let stopped = false;
    api
      .aiStatus()
      .then((next) => !stopped && setKind(next.kind))
      // Không hỏi được (mất mạng): cứ hiện, khung AI tự báo lỗi kèm cách xử lý.
      .catch(() => !stopped && setKind("model"));
    return () => {
      stopped = true;
    };
  }, [own]);
  if (own) return true;
  return kind === null ? null : kind !== "none";
}

/** Tên mô hình dễ đọc: "gemma3:4b" → "Gemma 3 4B". */
export function modelName(model: string | undefined): string {
  if (!model) return "mô hình";
  const match = /^gemma(\d+):(\d+)b/i.exec(model);
  return match ? `Gemma ${match[1]} ${match[2]}B` : model;
}

/** Một dòng trạng thái gọn cho đầu khung AI; bấm vào để chọn dịch vụ AI (hộp Trợ lý AI). */
export function ModelBadge({ status }: { status: AiStatus | null }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        className="vn-model-badge-button"
        title="Chọn dịch vụ AI"
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        <BadgeText status={status} />
      </button>
      {open ? <AiSettingsDialog onClose={() => setOpen(false)} /> : null}
    </>
  );
}

function BadgeText({ status }: { status: AiStatus | null }) {
  if (!status) return <span className="vn-model-badge">Trợ lý AI</span>;
  if (status.own) {
    return (
      <span className="vn-model-badge" data-state="ready" role="status">
        {vendorShort(status.own)} · {status.model} · khoá của bạn
      </span>
    );
  }
  if (status.kind === "none") {
    return (
      <span className="vn-model-badge" data-state="signed-out">
        Chưa có AI · thêm khoá
      </span>
    );
  }
  if (status.kind === "fake") {
    return <span className="vn-model-badge" data-state="fake">Mô hình chạy thử</span>;
  }
  if (status.cli) {
    return (
      <span
        className="vn-model-badge"
        data-state={status.ready ? "ready" : "signed-out"}
        role="status"
        title={status.ready ? "Dùng tài khoản đã đăng nhập trên máy chủ, không cần API key" : `Trên máy chủ, chạy: ${status.login ?? ""}`}
      >
        {modelName(status.model)} · {status.ready ? "tài khoản trên máy" : "chưa đăng nhập trên máy chủ"}
      </span>
    );
  }
  return (
    <span className="vn-model-badge" data-state={status.ready ? "ready" : "warming"} role="status">
      {modelName(status.model)} · {status.ready ? "sẵn sàng" : "đang khởi động…"}
    </span>
  );
}

/** Lời nhắn khi đang chờ mô hình: chạy trên CPU nên có thể lâu. */
export function waitingText(status: AiStatus | null, action: string): string {
  if (status?.kind !== "model") return `${action}…`;
  if (status.own) return `${vendorShort(status.own)} ${action.toLowerCase()}…`;
  if (status.cli) return `${modelName(status.model)} ${action.toLowerCase()}…`;
  return status.ready
    ? `${modelName(status.model)} ${action.toLowerCase()}… (chạy trên CPU, có thể mất tới một phút)`
    : `${modelName(status.model)} đang khởi động rồi ${action.toLowerCase()} (lần đầu mất khoảng 1–2 phút)…`;
}
