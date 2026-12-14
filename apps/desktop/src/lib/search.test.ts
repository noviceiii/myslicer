import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { Catalog } from "../types";
import { searchSettings } from "./search";

const catalog = JSON.parse(
  readFileSync(
    new URL("../../../../shared/settings-catalog.json", import.meta.url),
    "utf8",
  ),
) as Catalog;

describe("searchSettings", () => {
  it("hides advanced settings until they are requested", () => {
    const basic = searchSettings(catalog.settings, "", false);
    expect(basic.some((setting) => setting.id === "layer_height")).toBe(true);
    expect(basic.some((setting) => setting.id === "retraction_length")).toBe(
      false,
    );
    const advanced = searchSettings(catalog.settings, "", true);
    expect(advanced.some((setting) => setting.id === "retraction_length")).toBe(
      true,
    );
  });

  it("finds an advanced setting from one search", () => {
    const found = searchSettings(catalog.settings, "retraction", false);
    expect(found.map((setting) => setting.id)).toContain("retraction_length");
  });
});
