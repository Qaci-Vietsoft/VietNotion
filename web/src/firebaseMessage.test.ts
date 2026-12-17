import { describe, expect, it } from "vitest";

import { firebaseMessage, googleAccountHint } from "./firebase";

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
