/** Thay chữ như thể người dùng gõ, để vẫn hoàn tác được bằng ⌘Z. */
export function replaceText(
  input: HTMLInputElement | HTMLTextAreaElement,
  from: number,
  to: number,
  text: string,
): void {
  input.focus();
  input.setSelectionRange(from, to);
  // Ô nằm trong tab đã ẩn thì không nhận được con trỏ, và lệnh này sẽ gõ nhầm vào ô khác.
  if (document.activeElement === input && document.execCommand?.('insertText', false, text)) return;
  input.setRangeText(text, from, to, 'end');
  input.dispatchEvent(new Event('input', { bubbles: true }));
}
