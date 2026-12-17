import type { Auth, User } from "firebase/auth";

/**
 * Đăng nhập qua Firebase Auth cho bản đưa lên mạng. Cấu hình web của Firebase (không phải bí
 * mật) đọc từ biến `VITE_FIREBASE_*` lúc dựng; thiếu thì ứng dụng dùng đăng nhập phát triển.
 *
 * Firebase chỉ chứng minh danh tính: trình duyệt lấy ID token rồi đổi lấy phiên của chính máy
 * chủ VietNotion (`POST /api/auth/login`), mọi lời gọi sau vẫn dùng phiên đó. SDK được nạp
 * động để bản dựng phát triển không tải nó.
 */
const config = {
  apiKey: import.meta.env.VITE_FIREBASE_API_KEY as string | undefined,
  authDomain: import.meta.env.VITE_FIREBASE_AUTH_DOMAIN as string | undefined,
  projectId: import.meta.env.VITE_FIREBASE_PROJECT_ID as string | undefined,
  appId: import.meta.env.VITE_FIREBASE_APP_ID as string | undefined,
};

/** Tên miền chính của bản web (Cloudflare Pages); đã đăng ký làm địa chỉ quay về trong OAuth của Google. */
export const PAGES_HOST = "vietnotion-qaci.pages.dev";

/**
 * Đăng nhập Google chạy trên chính tên miền của trang thay vì `<project>.firebaseapp.com`.
 *
 * Kết quả đăng nhập kiểu chuyển trang nằm ở bộ nhớ của tên miền xử lý đăng nhập. Khi tên miền đó
 * khác trang, các trình duyệt chia bộ nhớ theo trang (Safari, trình duyệt trong Messenger/Facebook/
 * Zalo, WebView2 của vỏ máy tính) không cho đọc, nên báo "missing initial state" hoặc quay về màn
 * đăng nhập. Cách Firebase khuyến nghị: dùng tên miền của trang làm `authDomain` và chuyển
 * `/__/auth/*` sang Firebase (`deploy/pages/functions/__/auth`). Chỉ bật ở nơi có đường chuyển đó:
 * vỏ máy tính (mở trang Pages) và chính tên miền Pages; chạy cục bộ thì giữ cấu hình cũ.
 */
export function sameOriginAuthDomain(host: string, desktopShell: boolean): boolean {
  return desktopShell || host === PAGES_HOST;
}

const inDesktopShell = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
if (typeof window !== "undefined" && config.authDomain && sameOriginAuthDomain(window.location.host, inDesktopShell)) {
  config.authDomain = window.location.host;
}

/**
 * Trình duyệt nhúng trong ứng dụng mạng xã hội (mở link từ Messenger, Facebook, Zalo, Instagram…):
 * chặn cửa sổ bật lên và đôi khi chặn đăng nhập Google, nên màn đăng nhập gợi ý mở bằng trình duyệt.
 */
export function inAppBrowser(userAgent: string): boolean {
  return /FBAN|FBAV|FB_IAB|Messenger|Instagram|Zalo|Line\/|TikTok/i.test(userAgent);
}

export const firebaseEnabled = Boolean(config.apiKey && config.authDomain && config.projectId);

type AuthModule = typeof import("firebase/auth");

let authPromise: Promise<{ auth: Auth; mod: AuthModule }> | null = null;
/** Có giá trị khi SDK đã nạp xong: nút Google cần gọi được Firebase ngay trong cú bấm. */
let ready: { auth: Auth; mod: AuthModule } | null = null;

/**
 * Nạp SDK Firebase. Màn đăng nhập gọi hàm này ngay khi hiện, vì trình duyệt chỉ cho mở cửa sổ
 * đăng nhập Google khi lệnh mở chạy trong chính cú bấm — nạp SDK sau cú bấm là bị chặn.
 */
export function prepareFirebase(): Promise<{ auth: Auth; mod: AuthModule }> {
  if (!firebaseEnabled) return Promise.reject(new Error("Chưa cấu hình Firebase"));
  authPromise ??= (async () => {
    const [{ initializeApp }, mod] = await Promise.all([
      import("firebase/app"),
      import("firebase/auth"),
    ]);
    const auth = mod.getAuth(initializeApp(config));
    auth.languageCode = "vi";
    ready = { auth, mod };
    return ready;
  })();
  return authPromise;
}

async function auth(): Promise<Auth> {
  return (await prepareFirebase()).auth;
}

/** Kết quả một lần đăng nhập: có ID token dùng được, hoặc email còn chờ xác minh. */
export type FirebaseOutcome =
  | { kind: "token"; idToken: string }
  | { kind: "unverified"; email: string };

async function outcome(user: User): Promise<FirebaseOutcome> {
  if (!user.emailVerified) return { kind: "unverified", email: user.email ?? "" };
  // Làm mới để token mang `email_verified: true` ngay sau khi người dùng vừa bấm link xác minh.
  return { kind: "token", idToken: await user.getIdToken(true) };
}

function googleProvider(mod: AuthModule) {
  const provider = new mod.GoogleAuthProvider();
  provider.setCustomParameters({ prompt: "select_account" });
  return provider;
}

/**
 * Mở cửa sổ đăng nhập Google. Không có `await` nào trước `signInWithPopup`, để lệnh mở cửa sổ
 * vẫn nằm trong cú bấm của người dùng. Trình duyệt vẫn chặn thì chuyển cả trang sang Google
 * (kết quả nhận lại ở `finishRedirectSignIn` khi trang tải lại).
 */
export function signInWithGoogle(): Promise<FirebaseOutcome | null> {
  if (!ready) {
    return prepareFirebase().then(() => {
      throw new Error("Đang tải trình đăng nhập Google, bấm lại một lần nữa.");
    });
  }
  const { auth, mod } = ready;
  return mod.signInWithPopup(auth, googleProvider(mod)).then(
    (result) => outcome(result.user),
    async (reason: unknown) => {
      if ((reason as { code?: string } | null)?.code !== "auth/popup-blocked") throw reason;
      try {
        window.sessionStorage.setItem(REDIRECT_FLAG, "1");
      } catch {
        // Không ghi được sessionStorage thì sau khi quay về không nhận kết quả tự động;
        // người dùng bấm Google lần nữa là xong vì Firebase đã nhớ phiên.
      }
      await mod.signInWithRedirect(auth, googleProvider(mod));
      return null;
    },
  );
}

const REDIRECT_FLAG = "vn-google-redirect";

/**
 * Trang vừa quay về từ Google sau khi đăng nhập kiểu chuyển trang: lấy kết quả. Chỉ hỏi Firebase
 * khi chính trang này đã chuyển đi, vì `getRedirectResult` chậm và khoá màn đăng nhập trong lúc chờ.
 */
export async function finishRedirectSignIn(): Promise<FirebaseOutcome | null> {
  let pending = false;
  try {
    pending = window.sessionStorage.getItem(REDIRECT_FLAG) === "1";
    window.sessionStorage.removeItem(REDIRECT_FLAG);
  } catch {
    pending = false;
  }
  if (!pending) return null;
  const { auth, mod } = await prepareFirebase();
  const result = await mod.getRedirectResult(auth);
  return result ? outcome(result.user) : null;
}

export async function signInWithEmail(email: string, password: string): Promise<FirebaseOutcome> {
  const { signInWithEmailAndPassword } = await import("firebase/auth");
  const result = await signInWithEmailAndPassword(await auth(), email, password);
  return outcome(result.user);
}

/** Tạo tài khoản email + mật khẩu và gửi thư xác minh; chưa xác minh thì chưa vào được. */
export async function signUpWithEmail(email: string, password: string): Promise<FirebaseOutcome> {
  const { createUserWithEmailAndPassword, sendEmailVerification } = await import("firebase/auth");
  const result = await createUserWithEmailAndPassword(await auth(), email, password);
  await sendEmailVerification(result.user);
  return outcome(result.user);
}

/** Sau khi bấm link trong thư: tải lại trạng thái tài khoản rồi thử lấy token. */
export async function recheckVerification(): Promise<FirebaseOutcome | null> {
  const user = (await auth()).currentUser;
  if (!user) return null;
  await user.reload();
  return outcome(user);
}

export async function resendVerification(): Promise<void> {
  const { sendEmailVerification } = await import("firebase/auth");
  const user = (await auth()).currentUser;
  if (user) await sendEmailVerification(user);
}

export async function resetPassword(email: string): Promise<void> {
  const { sendPasswordResetEmail } = await import("firebase/auth");
  await sendPasswordResetEmail(await auth(), email);
}

export async function firebaseSignOut(): Promise<void> {
  if (!firebaseEnabled || authPromise === null) return;
  const { auth, mod } = await authPromise;
  await mod.signOut(auth);
}

/** Mã lỗi khi đăng nhập/tạo tài khoản bằng email mà tài khoản có thể đã tạo bằng Google. */
const GOOGLE_ACCOUNT_CODES = new Set([
  "auth/invalid-credential",
  "auth/wrong-password",
  "auth/user-not-found",
  "auth/email-already-in-use",
]);

/**
 * Gợi ý dùng nút Google khi người dùng gõ địa chỉ Gmail vào ô email. Tài khoản tạo bằng "Đăng nhập
 * bằng Google" không có mật khẩu riêng ở VietNotion, nên đăng nhập bằng email luôn báo sai.
 */
export function googleAccountHint(reason: unknown, email: string): string | null {
  const code = (reason as { code?: string } | null)?.code ?? "";
  const domain = email.trim().toLowerCase().split("@")[1] ?? "";
  if (!GOOGLE_ACCOUNT_CODES.has(code) || !["gmail.com", "googlemail.com"].includes(domain)) return null;
  return "Đây là tài khoản Gmail: hãy bấm nút “Tiếp tục với Google” ở trên. Tài khoản Google không cần mật khẩu riêng cho VietNotion.";
}

/** Mã lỗi Firebase thành câu tiếng Việt người dùng hiểu được. */
export function firebaseMessage(reason: unknown): string {
  const code = (reason as { code?: string } | null)?.code ?? "";
  const messages: Record<string, string> = {
    "auth/invalid-credential": "Email hoặc mật khẩu không đúng.",
    "auth/wrong-password": "Email hoặc mật khẩu không đúng.",
    "auth/user-not-found": "Email hoặc mật khẩu không đúng.",
    "auth/invalid-email": "Email không hợp lệ.",
    "auth/email-already-in-use": "Email này đã có tài khoản. Hãy đăng nhập hoặc dùng Quên mật khẩu.",
    "auth/weak-password": "Mật khẩu cần ít nhất 6 ký tự.",
    "auth/too-many-requests": "Thử sai quá nhiều lần. Đợi một lát rồi thử lại.",
    "auth/popup-closed-by-user": "Cửa sổ đăng nhập Google đã bị đóng.",
    "auth/cancelled-popup-request": "Cửa sổ đăng nhập Google đã bị đóng.",
    "auth/popup-blocked": "Trình duyệt chặn cửa sổ đăng nhập. Hãy cho phép cửa sổ bật lên rồi thử lại.",
    "auth/unauthorized-domain": "Tên miền này chưa được phép đăng nhập trong cấu hình Firebase.",
    "auth/network-request-failed": "Không kết nối được tới máy chủ đăng nhập. Kiểm tra mạng rồi thử lại.",
    "auth/operation-not-allowed": "Cách đăng nhập này chưa được bật trong Firebase.",
  };
  if (messages[code]) return messages[code];
  return reason instanceof Error ? reason.message : "Không đăng nhập được";
}
