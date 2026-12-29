/** Replaces text as if the user typed it, so ⌘Z still undoes it. */
export function replaceText(
  input: HTMLInputElement | HTMLTextAreaElement,
  from: number,
  to: number,
  text: string,
): void {
  input.focus();
  input.setSelectionRange(from, to);
  // A field in a hidden tab cannot take focus, and this command would type into another field.
  if (document.activeElement === input && document.execCommand?.('insertText', false, text)) return;
  input.setRangeText(text, from, to, 'end');
  input.dispatchEvent(new Event('input', { bubbles: true }));
}
