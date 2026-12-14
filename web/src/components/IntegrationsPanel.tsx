import { useCallback, useEffect, useRef, useState } from "react";

import { api, type ApiToken, type WebhookInfo } from "../api";
import { bookmarkletCode, mcpCommand, mcpConfig } from "./bookmarklet";
import { Panel } from "./Panel";

/**
 * Tích hợp ngoài (NOT-18.1, NOT-16.1): token API, cổng MCP cho trợ lý AI, web clipper và webhook.
 * Token luôn hành động đúng bằng quyền của chủ nó; webhook là của không gian nên chỉ quản trị viên thấy.
 */

type Tab = "token" | "mcp" | "clipper" | "webhook";

export function IntegrationsPanel({
  workspace,
  isAdmin,
  onClose,
}: {
  workspace: number;
  isAdmin: boolean;
  onClose: () => void;
}) {
  const [tab, setTab] = useState<Tab>("token");
  const [tokens, setTokens] = useState<ApiToken[] | null>(null);
  const [fresh, setFresh] = useState<{ name: string; token: string } | null>(null);
  const [name, setName] = useState("");
  const [scope, setScope] = useState<"read" | "write">("read");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const origin = window.location.origin;

  const loadTokens = useCallback(() => api.apiTokens().then((r) => setTokens(r.tokens)).catch((e: Error) => setError(e.message)), []);
  useEffect(() => {
    void loadTokens();
  }, [loadTokens]);

  async function run<T>(work: () => Promise<T>): Promise<T | undefined> {
    setBusy(true);
    setError(null);
    try {
      return await work();
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
      return undefined;
    } finally {
      setBusy(false);
    }
  }

  const tabs: Array<[Tab, string]> = [
    ["token", "Token API"],
    ["mcp", "Trợ lý AI (MCP)"],
    ["clipper", "Web clipper"],
    ...(isAdmin ? ([["webhook", "Webhook"]] as Array<[Tab, string]>) : []),
  ];

  return (
    <Panel title="Tích hợp" onClose={onClose} wide>
      <div role="tablist" className="vn-db-views" aria-label="Loại tích hợp">
        {tabs.map(([value, label]) => (
          <button key={value} type="button" role="tab" aria-selected={tab === value} onClick={() => setTab(value)}>
            {label}
          </button>
        ))}
      </div>
      {error ? <p className="vn-error">{error}</p> : null}

      {tab === "token" ? (
        <section aria-label="Token API">
          <p className="vn-hint">
            Token cho script, trợ lý AI và web clipper dùng VietNotion mà không cần đăng nhập. Token làm được đúng những gì bạn làm được; quyền
            “đọc” thì không ghi được gì. Token chỉ hiện đầy đủ <strong>một lần</strong> lúc tạo.
          </p>
          {fresh ? (
            <div role="status" className="vn-notice">
              Token “{fresh.name}” — hãy chép ngay, sẽ không hiện lại: <code className="vn-token">{fresh.token}</code>{" "}
              <button type="button" onClick={() => void navigator.clipboard?.writeText(fresh.token)}>
                Sao chép
              </button>
            </div>
          ) : null}
          <form
            className="vn-audit-bar"
            onSubmit={(event) => {
              event.preventDefault();
              void run(async () => {
                const made = await api.createApiToken(name.trim(), scope);
                setFresh({ name: made.name, token: made.token });
                setName("");
                await loadTokens();
              });
            }}
          >
            <input aria-label="Tên token" placeholder="Tên token, ví dụ: Claude Desktop" value={name} onChange={(e) => setName(e.target.value)} />
            <select aria-label="Quyền của token" value={scope} onChange={(e) => setScope(e.target.value as "read" | "write")}>
              <option value="read">Chỉ đọc</option>
              <option value="write">Đọc và ghi</option>
            </select>
            <button type="submit" disabled={busy || !name.trim()}>
              Tạo token
            </button>
          </form>
          {tokens && tokens.length === 0 ? <p className="vn-hint">Chưa có token nào.</p> : null}
          {tokens && tokens.length ? (
            <table className="vn-audit-table">
              <thead>
                <tr>
                  <th scope="col">Tên</th>
                  <th scope="col">Quyền</th>
                  <th scope="col">Dùng lần cuối</th>
                  <th scope="col" />
                </tr>
              </thead>
              <tbody>
                {tokens.map((token) => (
                  <tr key={token.id}>
                    <td>
                      {token.name} <span className="vn-hint">{token.prefix}…</span>
                    </td>
                    <td>{token.scope === "write" ? "Đọc và ghi" : "Chỉ đọc"}</td>
                    <td>{token.last_used_at ? new Date(token.last_used_at).toLocaleString("vi-VN") : <span className="vn-hint">chưa dùng</span>}</td>
                    <td>
                      <button
                        type="button"
                        disabled={busy}
                        aria-label={`Thu hồi token ${token.name}`}
                        onClick={() => void run(async () => { await api.revokeApiToken(token.id); await loadTokens(); })}
                      >
                        Thu hồi
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : null}
        </section>
      ) : null}

      {tab === "mcp" ? (
        <section aria-label="Cổng MCP">
          <p>
            Cho trợ lý AI bên ngoài (Claude Code, Claude Desktop, IDE…) tìm, đọc và ghi trang VietNotion qua giao thức MCP, theo đúng quyền của chủ
            token. Địa chỉ: <code>{origin}/api/mcp</code>
          </p>
          <p className="vn-hint">
            Nội dung trả về đã được <strong>che thông tin cá nhân</strong> (căn cước, điện thoại, email…) trước khi tới mô hình bên ngoài. Tạo một
            token ở tab “Token API” rồi thay <code>&lt;TOKEN&gt;</code> bên dưới.
          </p>
          <h4>Claude Code</h4>
          <pre className="vn-pre">{mcpCommand(origin)}</pre>
          <h4>Client đọc tệp cấu hình JSON</h4>
          <pre className="vn-pre">{mcpConfig(origin)}</pre>
          <p className="vn-hint">Công cụ: list_workspaces, search_pages, read_page; với token quyền ghi: create_page, append_to_page.</p>
        </section>
      ) : null}

      {tab === "clipper" ? <ClipperTab workspace={workspace} origin={origin} onError={setError} /> : null}

      {tab === "webhook" && isAdmin ? <WebhookTab workspace={workspace} run={run} /> : null}
    </Panel>
  );
}

function ClipperTab({ workspace, origin, onError }: { workspace: number; origin: string; onError: (message: string | null) => void }) {
  const [code, setCode] = useState<string | null>(null);
  const link = useRef<HTMLAnchorElement>(null);
  // React không cho đặt `javascript:` vào href bằng JSX; đặt trực tiếp vào phần tử.
  useEffect(() => {
    if (code && link.current) link.current.setAttribute("href", code);
  }, [code]);
  return (
    <section aria-label="Web clipper">
      <p>
        Lưu trang web đang xem (hoặc phần đang bôi đen) vào không gian này. Máy chủ VietNotion không tự tải trang web nào: nội dung được trích ngay
        trong trình duyệt của bạn.
      </p>
      <h4>Bookmarklet</h4>
      <p className="vn-hint">Tạo một token quyền ghi riêng cho clipper, rồi kéo nút bên dưới vào thanh dấu trang. Một số trang chặn bookmarklet; khi đó dùng tiện ích.</p>
      {code ? (
        <p>
          <a ref={link} className="vn-clipper-link" draggable onClick={(e) => e.preventDefault()}>
            📎 Lưu vào VietNotion
          </a>{" "}
          <span className="vn-hint">← kéo vào thanh dấu trang</span>
        </p>
      ) : (
        <button
          type="button"
          onClick={() => {
            onError(null);
            api
              .createApiToken(`Web clipper ${new Date().toLocaleDateString("vi-VN")}`, "write")
              .then((made) => setCode(bookmarkletCode(origin, made.token, workspace)))
              .catch((e: Error) => onError(e.message));
          }}
        >
          Tạo bookmarklet
        </button>
      )}
      <h4>Tiện ích trình duyệt</h4>
      <p className="vn-hint">
        Thư mục <code>tools/clipper</code> trong mã nguồn là tiện ích Chrome/Edge: <em>chrome://extensions → Developer mode → Load unpacked</em>. Mã không
        gian hiện tại là <strong>{workspace}</strong>.
      </p>
    </section>
  );
}

function WebhookTab({ workspace, run }: { workspace: number; run: <T>(work: () => Promise<T>) => Promise<T | undefined> }) {
  const [hooks, setHooks] = useState<WebhookInfo[] | null>(null);
  const [events, setEvents] = useState<string[]>([]);
  const [url, setUrl] = useState("");
  const [chosen, setChosen] = useState<string[]>([]);
  const [secret, setSecret] = useState<string | null>(null);
  const [verdict, setVerdict] = useState<Record<number, string>>({});

  const load = useCallback(
    () =>
      api.webhooks(workspace).then((r) => {
        setHooks(r.webhooks);
        setEvents(r.events.filter((e) => e !== "ping"));
      }),
    [workspace],
  );
  useEffect(() => {
    void run(load);
  }, [load, run]);

  return (
    <section aria-label="Webhook">
      <p className="vn-hint">
        Khi có sự kiện trong không gian, VietNotion gửi một yêu cầu POST (JSON, ký HMAC-SHA256 trong tiêu đề <code>X-VietNotion-Signature</code>) tới địa chỉ{" "}
        <strong>https</strong> của bạn. Gói tin chỉ có siêu dữ liệu (loại sự kiện, tên trang, người làm), không có nội dung trang.
      </p>
      {secret ? (
        <div role="status" className="vn-notice">
          Bí mật ký — chép ngay, sẽ không hiện lại: <code className="vn-token">{secret}</code>
        </div>
      ) : null}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void run(async () => {
            const made = await api.createWebhook(workspace, url.trim(), chosen);
            setSecret(made.secret);
            setUrl("");
            setChosen([]);
            await load();
          });
        }}
      >
        <input aria-label="Địa chỉ webhook" placeholder="https://example.com/vietnotion-hook" value={url} onChange={(e) => setUrl(e.target.value)} />
        <fieldset className="vn-events">
          <legend>Sự kiện (không chọn = tất cả)</legend>
          {events.map((event) => (
            <label key={event}>
              <input
                type="checkbox"
                checked={chosen.includes(event)}
                onChange={(e) => setChosen((now) => (e.target.checked ? [...now, event] : now.filter((x) => x !== event)))}
              />{" "}
              {event}
            </label>
          ))}
        </fieldset>
        <button type="submit" disabled={!url.trim()}>
          Thêm webhook
        </button>
      </form>
      {hooks && hooks.length === 0 ? <p className="vn-hint">Chưa có webhook nào.</p> : null}
      {hooks?.map((hook) => (
        <div key={hook.id} className="vn-webhook-row">
          <strong>{hook.url}</strong>{" "}
          <span className="vn-hint">
            {hook.events.length ? hook.events.join(", ") : "mọi sự kiện"}
            {hook.active ? "" : " · đã tự tắt vì lỗi liên tiếp"}
            {hook.last_status ? ` · lần cuối: ${hook.last_status}` : ""}
            {hook.last_error ? ` · ${hook.last_error}` : ""}
          </span>{" "}
          <button
            type="button"
            onClick={() =>
              void run(async () => {
                const result = await api.testWebhook(workspace, hook.id);
                setVerdict((now) => ({ ...now, [hook.id]: result.ok ? "Gửi thử thành công." : `Thất bại: ${result.error ?? result.status}` }));
                await load();
              })
            }
          >
            Gửi thử
          </button>{" "}
          <button
            type="button"
            aria-label={`Xoá webhook ${hook.url}`}
            onClick={() => {
              if (window.confirm("Xoá webhook này?")) void run(async () => { await api.deleteWebhook(workspace, hook.id); await load(); });
            }}
          >
            Xoá
          </button>
          {verdict[hook.id] ? <div role="status" className="vn-hint">{verdict[hook.id]}</div> : null}
        </div>
      ))}
    </section>
  );
}
