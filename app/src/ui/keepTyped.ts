type TextBox = HTMLInputElement | HTMLTextAreaElement;

const isTextBox = (target: EventTarget | null): target is TextBox =>
  target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement;

/** Goes around the value React keeps on the element, or React takes the text as already told. */
function put(box: TextBox, text: string): void {
  const kind = box instanceof HTMLInputElement ? HTMLInputElement : HTMLTextAreaElement;
  Object.getOwnPropertyDescriptor(kind.prototype, 'value')?.set?.call(box, text);
}

/**
 * React hears `input` only at its root, on the way up. Work waiting from an earlier answer can render
 * before that, between two listeners of the same event, and puts the old value back into the box: what was
 * typed is gone and `onChange` is never called. This remembers the text first and returns it at the box.
 */
export function keepTyped(): void {
  const remember = ({ target }: Event) => {
    if (!isTextBox(target)) return;
    const { value, selectionStart, selectionEnd } = target;
    const giveBack = () => {
      if (target.value === value) return;
      put(target, value);
      // Number and email boxes have no selection.
      if (selectionStart !== null) target.setSelectionRange(selectionStart, selectionEnd);
    };
    target.addEventListener('input', giveBack, { capture: true, once: true });
  };
  window.addEventListener('input', remember, true);
}
