import { useEffect, useState } from "react";

import { api, storeToken } from "../api";
import {
  finishRedirectSignIn,
  firebaseEnabled,
  firebaseMessage,
  prepareFirebase,
  recheckVerification,
  resendVerification,
  resetPassword,
  signInWithEmail,
  signInWithGoogle,
  signUpWithEmail,
  type FirebaseOutcome,
} from "../firebase";

/**
 * Màn đăng nhập. Bản đưa lên mạng (có cấu hình Firebase) đăng nhập bằng Google hoặc email +
 * mật khẩu; bản chạy ở máy dùng đăng nhập phát triển gõ tên, chỉ hoạt động khi máy chủ chạy với
 * `VIETNOTION_DEV_AUTH=true`.
 */
/**
 * Trang đăng nhập riêng: một thẻ ở giữa, phía sau là khung ứng dụng làm mờ (dựng bằng CSS, chỉ để
 * trang trí nên ẩn khỏi trình đọc màn hình). Có đường về trang giới thiệu.
 */
function SignInLayout({ children, signup = false }: { children: React.ReactNode; signup?: boolean }) {
  return (
    <main className="vn-auth">
      <div className="vn-auth-backdrop" aria-hidden="true">
        <div className="vn-auth-ghost-side">
          {Array.from({ length: 10 }, (_, i) => (
            <i key={i} style={{ width: `${50 + ((i * 37) % 40)}%` }} />
          ))}
        </div>
        <div className="vn-auth-ghost-main">
          <b />
          <i />
          <i />
          <i />
          <div>
            <u />
            <u />
            <u />
          </div>
        </div>
      </div>
      <div className="vn-auth-card">
        <a className="vn-auth-back" href="#/">
          ← Trang chủ
        </a>
        <span className="vn-auth-logo" aria-hidden="true">
          V
        </span>
        <h1>VietNotion: không gian làm việc của công ty.</h1>
        <p className="vn-auth-sub">{signup ? "Tạo tài khoản để bắt đầu" : "Đăng nhập để tiếp tục"}</p>
        {children}
      </div>
    </main>
  );
}

export function SignIn({ onSignedIn, signup = false }: { onSignedIn: (token: string) => void; signup?: boolean }) {
  return firebaseEnabled ? (
    <FirebaseSignIn onSignedIn={onSignedIn} signup={signup} />
  ) : (
    <DevSignIn onSignedIn={onSignedIn} />
  );
}

function DevSignIn({ onSignedIn }: { onSignedIn: (token: string) => void }) {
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
    <SignInLayout>
      <form onSubmit={submit}>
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
    </SignInLayout>
  );
}

function FirebaseSignIn({ onSignedIn, signup: startSignup }: { onSignedIn: (token: string) => void; signup: boolean }) {
  const [mode, setMode] = useState<"signin" | "signup">(startSignup ? "signup" : "signin");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);

  /** Chạy một bước Firebase; có ID token thì đổi lấy phiên của máy chủ VietNotion. */
  async function run(step: () => Promise<FirebaseOutcome | null | void>) {
    setBusy(true);
    setError(null);
    setInfo(null);
    try {
      const result = await step();
      if (!result) return;
      if (result.kind === "unverified") {
        setPending(result.email);
        return;
      }
      const { token } = await api.loginWithFirebase(result.idToken);
      storeToken(token);
      onSignedIn(token);
    } catch (reason) {
      setError(firebaseMessage(reason));
    } finally {
      setBusy(false);
    }
  }

  // Nạp SDK ngay khi màn hiện (để nút Google mở được cửa sổ), và nhận kết quả nếu trang vừa
  // quay về từ Google sau đăng nhập kiểu chuyển trang.
  useEffect(() => {
    let cancelled = false;
    prepareFirebase()
      .then(() => {
        if (cancelled) return;
        setLoaded(true);
        void run(finishRedirectSignIn);
      })
      .catch((reason) => {
        if (!cancelled) setError(firebaseMessage(reason));
      });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  if (pending !== null) {
    return (
      <SignInLayout>
        <form onSubmit={(event) => event.preventDefault()}>
          <h2>Xác minh email</h2>
          <p>
            Đã gửi thư xác minh tới <strong>{pending}</strong>. Bấm link trong thư (xem cả mục
            Spam), rồi quay lại đây.
          </p>
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                const result = await recheckVerification();
                if (result?.kind === "unverified") {
                  setError("Email vẫn chưa được xác minh. Bấm link trong thư rồi thử lại.");
                  return null;
                }
                return result;
              })
            }
          >
            {busy ? "Đang kiểm…" : "Tôi đã xác minh"}
          </button>
          <button
            type="button"
            className="vn-link-button"
            disabled={busy}
            onClick={() =>
              void run(async () => {
                await resendVerification();
                setInfo("Đã gửi lại thư xác minh.");
              })
            }
          >
            Gửi lại thư
          </button>
          <button
            type="button"
            className="vn-link-button"
            disabled={busy}
            onClick={() => {
              setPending(null);
              setError(null);
              setInfo(null);
            }}
          >
            Dùng tài khoản khác
          </button>
          {info ? <p role="status">{info}</p> : null}
          {error ? <p className="vn-error">{error}</p> : null}
        </form>
      </SignInLayout>
    );
  }

  const signup = mode === "signup";
  return (
    <SignInLayout signup={signup}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void run(() =>
            signup
              ? signUpWithEmail(email.trim(), password)
              : signInWithEmail(email.trim(), password),
          );
        }}
      >
                <button type="button" disabled={busy || !loaded} onClick={() => void run(signInWithGoogle)}>
          Đăng nhập bằng Google
        </button>
        <p className="vn-signin-or">hoặc dùng email</p>
        <label htmlFor="email">Email</label>
        <input
          id="email"
          type="email"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
          autoComplete="email"
          required
        />
        <label htmlFor="password">Mật khẩu</label>
        <input
          id="password"
          type="password"
          value={password}
          onChange={(event) => setPassword(event.target.value)}
          autoComplete={signup ? "new-password" : "current-password"}
          minLength={6}
          required
        />
        <button type="submit" disabled={busy || email.trim() === "" || password === ""}>
          {busy ? "Đang xử lý…" : signup ? "Tạo tài khoản" : "Đăng nhập"}
        </button>
        <button
          type="button"
          className="vn-link-button"
          onClick={() => {
            setMode(signup ? "signin" : "signup");
            setError(null);
            setInfo(null);
          }}
        >
          {signup ? "Đã có tài khoản? Đăng nhập" : "Chưa có tài khoản? Tạo tài khoản"}
        </button>
        {signup ? null : (
          <button
            type="button"
            className="vn-link-button"
            disabled={busy}
            onClick={() => {
              if (email.trim() === "") {
                setError("Nhập email trước, rồi bấm Quên mật khẩu.");
                return;
              }
              void run(async () => {
                await resetPassword(email.trim());
                setInfo(`Nếu ${email.trim()} có tài khoản, thư đặt lại mật khẩu đã được gửi.`);
              });
            }}
          >
            Quên mật khẩu
          </button>
        )}
        {info ? <p role="status">{info}</p> : null}
        {error ? <p className="vn-error">{error}</p> : null}
      </form>
    </SignInLayout>
  );
}
