import { describe, expect, it } from "vitest";
import { parseThemeChoice, resolveTheme } from "./theme";

describe("tema", () => {
  it("sistem seçimi işletim sisteminin ayarını izler", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
    expect(resolveTheme("dark", false)).toBe("dark");
  });
  it("bilinmeyen kayıtlı değer sistem sayılır", () => {
    expect(parseThemeChoice(null)).toBe("system");
    expect(parseThemeChoice("mor")).toBe("system");
    expect(parseThemeChoice("dark")).toBe("dark");
  });
});
