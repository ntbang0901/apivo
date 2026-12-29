/** The text field the user is or was just in, so menus, commands and shortcuts act on it. */
export interface FocusedText {
  element: HTMLElement;
  /** The tree item or draft holding this field. */
  item: string | null;
  selected: () => string;
  /** Replaces the selected text. Missing when the field is read only. */
  replace?: ((text: string) => void) | undefined;
  /**
   * Turns the selected text into a variable reference. Returns `false` when it cannot be turned into one.
   * Missing when the field cannot use variables.
   */
  use?: ((name: string) => boolean) | undefined;
  /** A name to suggest for the selected value, guessed from the text around it. */
  hint: () => string;
  /** The `{{variable}}` text at the cursor. */
  variable: () => HTMLElement | null;
  openCard: (place: HTMLElement) => void;
}

let current: FocusedText | null = null;

export const focusText = (text: FocusedText): void => {
  current = text;
};

/** The command palette takes focus, so the field is remembered until it disappears or another is chosen. */
export const focusedText = (): FocusedText | null =>
  current?.element.isConnected && current.element.checkVisibility?.() !== false ? current : null;

/** The field name right before a JSON value: `"token": "` gives `token`. */
export const fieldBefore = (text: string): string =>
  /["']?([^"'\s{},:]+)["']?\s*[:=]\s*["']?$/.exec(text.slice(-200))?.[1] ?? '';
