import type { Setting } from "../types";

export function searchSettings(
  settings: Setting[],
  query: string,
  showAdvanced: boolean,
): Setting[] {
  const needle = query.trim().toLowerCase();
  return settings.filter((setting) => {
    if (needle.length === 0) {
      return showAdvanced || setting.level === "basic";
    }
    const haystack =
      `${setting.label} ${setting.description} ${setting.group} ${setting.id}`.toLowerCase();
    return haystack.includes(needle);
  });
}
