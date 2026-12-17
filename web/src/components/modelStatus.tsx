import { useEffect, useState } from "react";

import { api, type AiStatus } from "../api";

/**
 * Trạng thái mô hình cho các khung AI. Mô hình chạy trên CPU ở một máy tự tắt khi không dùng, nên
 * mở khung là nạp sẵn luôn, rồi hỏi lại vài giây một lần cho tới khi sẵn sàng.
 */
export function useModelStatus(): AiStatus | null {
  const [status, setStatus] = useState<AiStatus | null>(null);
  useEffect(() => {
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
  }, []);
  return status;
}

/** Tên mô hình dễ đọc: "gemma3:4b" → "Gemma 3 4B". */
export function modelName(model: string | undefined): string {
  if (!model) return "mô hình";
  const match = /^gemma(\d+):(\d+)b/i.exec(model);
  return match ? `Gemma ${match[1]} ${match[2]}B` : model;
}

/** Một dòng trạng thái gọn cho đầu khung AI. */
export function ModelBadge({ status }: { status: AiStatus | null }) {
  if (!status || status.kind === "none") return null;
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
  if (status.cli) return `${modelName(status.model)} ${action.toLowerCase()}…`;
  return status.ready
    ? `${modelName(status.model)} ${action.toLowerCase()}… (chạy trên CPU, có thể mất tới một phút)`
    : `${modelName(status.model)} đang khởi động rồi ${action.toLowerCase()} (lần đầu mất khoảng 1–2 phút)…`;
}
