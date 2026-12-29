interface Words {
  /** `null` for a setting that has no name on any page. */
  name: (path: string) => string | null;
  value: (path: string, value: unknown) => string;
}

let words: Words = { name: () => null, value: (_, value) => String(value) };

/** The settings pages own these names; places that only mention a setting read them here. */
export const tellSettings = (given: Words): void => {
  words = given;
};

export const settingName = (path: string): string => words.name(path) ?? path;

/** `value` is written as JSON. Empty only when nothing readable can be said, so then the JSON stays. */
export function settingValue(path: string, value: string): string {
  try {
    return words.value(path, JSON.parse(value)) || value;
  } catch {
    return value;
  }
}
