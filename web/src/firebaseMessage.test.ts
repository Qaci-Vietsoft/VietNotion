import { describe, expect, it } from "vitest";

import { PAGES_HOST, firebaseMessage, googleAccountHint, inAppBrowser, sameOriginAuthDomain } from "./firebase";

const error = (code: string) => Object.assign(new Error(code), { code });

describe("googleAccountHint", () => {
  it("gmail_dang_nhap_bang_email_sai_thi_chi_sang_nut_google", () => {
    for (const code of ["auth/invalid-credential", "auth/user-not-found", "auth/wrong-password", "auth/email-already-in-use"]) {
      expect(googleAccountHint(error(code), " An.Nguyen@Gmail.com ")).toMatch(/Tiếp tục với Google/);
    }
    expect(googleAccountHint(error("auth/invalid-credential"), "an@googlemail.com")).not.toBeNull();
  });

  it("email_khac_hoac_loi_khac_thi_khong_goi_y", () => {
    expect(googleAccountHint(error("auth/invalid-credential"), "an@congty.vn")).toBeNull();
    expect(googleAccountHint(error("auth/too-many-requests"), "an@gmail.com")).toBeNull();
    expect(googleAccountHint(new Error("x"), "an@gmail.com")).toBeNull();
  });

  it("thong_bao_chung_van_giu_nguyen", () => {
    expect(firebaseMessage(error("auth/invalid-credential"))).toBe("Email hoặc mật khẩu không đúng.");
  });
});

describe("sameOriginAuthDomain", () => {
  it("ban_pages_va_vo_may_tinh_dang_nhap_cung_ten_mien", () => {
    expect(sameOriginAuthDomain(PAGES_HOST, false)).toBe(true);
    expect(sameOriginAuthDomain("tauri.localhost", true)).toBe(true);
  });

  it("chay_cuc_bo_hoac_ban_xem_truoc_thi_giu_firebaseapp", () => {
    expect(sameOriginAuthDomain("127.0.0.1:3001", false)).toBe(false);
    expect(sameOriginAuthDomain("e1996fd2.vietnotion-qaci.pages.dev", false)).toBe(false);
  });
});

describe("inAppBrowser", () => {
  it("nhan_ra_trinh_duyet_trong_messenger_facebook_zalo", () => {
    expect(inAppBrowser("Mozilla/5.0 (Linux; Android 13) [FB_IAB/Orca-Android;FBAV/450.0;]")).toBe(true);
    expect(inAppBrowser("Mozilla/5.0 (iPhone) Mobile/15E148 [FBAN/MessengerForiOS;FBAV/450]")).toBe(true);
    expect(inAppBrowser("Mozilla/5.0 (Linux; Android 13) Zalo android/12")).toBe(true);
  });

  it("trinh_duyet_thuong_thi_khong", () => {
    expect(inAppBrowser("Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) Version/18.0 Mobile/15E148 Safari/604.1")).toBe(false);
    expect(inAppBrowser("Mozilla/5.0 (Windows NT 10.0) Chrome/131.0 Safari/537.36")).toBe(false);
  });
});
