import { useState } from "react";

import { api, storeToken } from "../api";

/**
 * Đăng nhập phát triển: máy chủ nhận `{"subject"}` và trả `{"token"}`, dùng tiếp ở tiêu đề
 * `Authorization: Bearer`. Chỉ hoạt động khi máy chủ chạy với `VIETNOTION_DEV_AUTH=true`.
 */
export function SignIn({ onSignedIn }: { onSignedIn: (token: string) => void }) {
  const [subject, setSubject] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function submit(event: React.FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const { token } = await api.login(subject.trim());
      storeToken(token);
      onSignedIn(token);
    } catch (reason) {
      setError(
        reason instanceof Error
          ? `Không đăng nhập được: ${reason.message}`
          : "Không đăng nhập được",
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <main className="vn-signin">
      <form onSubmit={submit}>
        <h1>VietNotion</h1>
        <label htmlFor="subject">Tên người dùng</label>
        <input
          id="subject"
          value={subject}
          onChange={(event) => setSubject(event.target.value)}
          placeholder="ví dụ: an.nguyen"
          autoComplete="username"
          required
        />
        <button type="submit" disabled={busy || subject.trim() === ""}>
          {busy ? "Đang vào…" : "Vào không gian làm việc"}
        </button>
        {error ? <p className="vn-error">{error}</p> : null}
      </form>
    </main>
  );
}
