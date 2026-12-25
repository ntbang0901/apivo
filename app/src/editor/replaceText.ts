/** Thay chữ như thể người dùng gõ, để vẫn hoàn tác được bằng ⌘Z. */
export function replaceText(
  input: HTMLTextAreaElement,
  from: number,
  to: number,
  text: string,
): void {
  input.focus();
  input.setSelectionRange(from, to);
  if (document.execCommand?.('insertText', false, text)) return;
  input.setRangeText(text, from, to, 'end');
  input.dispatchEvent(new Event('input', { bubbles: true }));
}
