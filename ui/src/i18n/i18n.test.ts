import { describe, expect, it } from "vitest";
import { MESSAGES, resolveLocale, translate } from "./index";

function keys(o: object, prefix = ""): string[] {
  return Object.entries(o).flatMap(([k, v]) =>
    typeof v === "string" ? [`${prefix}${k}`] : keys(v as object, `${prefix}${k}.`),
  );
}

describe("i18n", () => {
  it("every locale has exactly the same keys", () => {
    expect(keys(MESSAGES.en).sort()).toEqual(keys(MESSAGES.id).sort());
  });

  it("no string is empty and placeholders match across locales", () => {
    const ph = (s: string) => (s.match(/\{\w+\}/g) ?? []).sort().join(",");
    for (const k of keys(MESSAGES.id)) {
      const a = translate("id", k as never);
      const b = translate("en", k as never);
      expect(a.trim(), k).not.toBe("");
      expect(b.trim(), k).not.toBe("");
      expect(ph(a), k).toBe(ph(b));
    }
  });

  it("Indonesian copy addresses the user as Anda, never kamu", () => {
    for (const k of keys(MESSAGES.id)) expect(translate("id", k as never), k).not.toMatch(/\bkamu\b/i);
  });

  it("fills placeholders", () => {
    expect(translate("id", "common.seconds", { n: "0,8" })).toBe("0,8 dtk");
    expect(translate("en", "about.version", { v: "1.0.0" })).toBe("Version 1.0.0");
  });

  it("resolves the locale from the setting, then the system language", () => {
    expect(resolveLocale("en", "id-ID")).toBe("en");
    expect(resolveLocale("auto", "id-ID")).toBe("id");
    expect(resolveLocale("auto", "ja-JP")).toBe("en");
  });
});
