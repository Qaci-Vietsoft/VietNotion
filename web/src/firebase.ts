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

export const firebaseEnabled = Boolean(config.apiKey && config.authDomain && config.projectId);

let authPromise: Promise<Auth> | null = null;

async function auth(): Promise<Auth> {
  if (!firebaseEnabled) throw new Error("Chưa cấu hình Firebase");
  authPromise ??= (async () => {
    const [{ initializeApp }, { getAuth }] = await Promise.all([
      import("firebase/app"),
      import("firebase/auth"),
    ]);
    const auth = getAuth(initializeApp(config));
    auth.languageCode = "vi";
    return auth;
  })();
  return authPromise;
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

export async function signInWithGoogle(): Promise<FirebaseOutcome> {
  const { GoogleAuthProvider, signInWithPopup } = await import("firebase/auth");
  const provider = new GoogleAuthProvider();
  provider.setCustomParameters({ prompt: "select_account" });
  const result = await signInWithPopup(await auth(), provider);
  return outcome(result.user);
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
  const { signOut } = await import("firebase/auth");
  await signOut(await auth());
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
