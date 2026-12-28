/**
 * Saving a draft gives it a new ID and a new tab, and the field the user was typing in goes with the
 * old one. The same field of the new tab takes the keyboard over, with the caret where it was.
 */
interface Held {
  id: string;
  field: Element;
  tag: string;
  label: string;
  nth: number;
  caret: [number, number] | null;
}

let held: Held | null = null;

type Field = HTMLInputElement | HTMLTextAreaElement;

const isField = (element: Element): element is Field =>
  element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;

const labelOf = (element: Element) =>
  element.getAttribute('aria-label') ?? (isField(element) ? '' : (element.textContent ?? ''));

const twinsOf = (frame: Element, { tag, label }: Pick<Held, 'tag' | 'label'>) =>
  [...frame.querySelectorAll<HTMLElement>(tag)].filter((one) => labelOf(one) === label);

/**
 * Remembers the field of item `id` that has the keyboard. Call before asking where to save: the
 * draft leaves the screen as soon as it has a place.
 */
export function holdField(id: string): void {
  const field = document.activeElement;
  const frame = field?.closest('[data-item]');
  held = null;
  if (!field || !frame || frame.getAttribute('data-item') !== id) return;
  const key = { tag: field.localName, label: labelOf(field) };
  const nth = twinsOf(frame, key).indexOf(field as HTMLElement);
  // Checkboxes and the like have no caret, and say so with `null`.
  const caret: Held['caret'] =
    isField(field) && field.selectionStart !== null
      ? [field.selectionStart, field.selectionEnd ?? field.selectionStart]
      : null;
  held = { ...key, id, field, nth, caret };
}

export function dropField(): void {
  held = null;
}

/** What was item `from` is now item `to`. */
export function handOver(from: string, to: string): void {
  if (held?.id === from) held.id = to;
}

/** A tab that has just been selected may take a frame or two to be laid out. */
const FRAMES = 3;

/** Call when the content of `id` is on screen. */
export function takeOver(id: string, frame: Element | null): void {
  if (!held || !frame || held.id !== id) return;
  const { field: old, caret, nth, ...key } = held;
  held = null;
  const go = (left: number) => {
    const now = document.activeElement;
    // The user already went somewhere else.
    if (now !== document.body && now !== old) return;
    const field = twinsOf(frame, key)[nth];
    field?.focus();
    if (!field || document.activeElement !== field) {
      if (left) requestAnimationFrame(() => go(left - 1));
    } else if (caret && isField(field)) field.setSelectionRange(...caret);
  };
  go(FRAMES);
}
