import { beforeEach, describe, expect, it } from "vitest";

import { ACCENTS, nextTheme, setAccent, setTheme, storedAccent, storedTheme } from "./theme";

/** Nút Giao diện: Sáng → Tối → Theo máy, nhớ lựa chọn, đặt `data-theme` đúng cách VietSoft. */
describe("giao diện sáng / tối", () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute("data-theme");
  });

  it("mac_dinh_theo_may_va_khong_dat_data_theme", () => {
    expect(storedTheme()).toBe("system");
    expect(document.documentElement.hasAttribute("data-theme")).toBe(false);
  });

  it("bam_lan_luot_sang_toi_theo_may", () => {
    expect(nextTheme("system")).toBe("light");
    expect(nextTheme("light")).toBe("dark");
    expect(nextTheme("dark")).toBe("system");
  });

  it("chon_sang_hay_toi_thi_nho_va_dat_data_theme_theo_may_thi_bo", () => {
    setTheme("dark");
    expect(storedTheme()).toBe("dark");
    expect(document.documentElement.getAttribute("data-theme")).toBe("dark");
    setTheme("light");
    expect(document.documentElement.getAttribute("data-theme")).toBe("light");
    setTheme("system");
    expect(storedTheme()).toBe("system");
    expect(document.documentElement.hasAttribute("data-theme")).toBe(false);
  });
});

describe("màu nhấn", () => {
  beforeEach(() => {
    localStorage.clear();
    document.documentElement.removeAttribute("data-accent");
  });

  it("mac_dinh_la_tim_va_khong_dat_data_accent", () => {
    expect(storedAccent()).toBe("indigo");
    expect(document.documentElement.hasAttribute("data-accent")).toBe(false);
  });

  it("chon_mau_thi_nho_va_dat_data_accent_chon_lai_tim_thi_bo", () => {
    setAccent("green");
    expect(storedAccent()).toBe("green");
    expect(document.documentElement.getAttribute("data-accent")).toBe("green");
    setAccent("indigo");
    expect(storedAccent()).toBe("indigo");
    expect(document.documentElement.hasAttribute("data-accent")).toBe(false);
  });

  it("gia_tri_la_trong_bo_nho_thi_quay_ve_tim", () => {
    localStorage.setItem("vietnotion.accent", "vang-kim");
    expect(storedAccent()).toBe("indigo");
  });

  it("moi_mau_deu_co_ten_tieng_viet", () => {
    expect(ACCENTS.map((accent) => accent.label)).toEqual(["Tím", "Xanh dương", "Xanh ngọc", "Xanh lá", "Cam", "Hồng"]);
  });
});
