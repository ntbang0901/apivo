/** Chỗ mà trình duyệt hoặc CodeMirror tự biết chèn thứ được thả vào. */
const TAKES_TEXT = 'input, textarea, [contenteditable]';
const TAKES_FILES = '.cm-content';

/** Thả file hay đường link trượt ra ngoài chỗ nhận thì WebKit mở nó thay cho cả app. */
export function keepDropsInside(): () => void {
  const refuse = (event: DragEvent) => {
    const { dataTransfer, target } = event;
    const takes = dataTransfer?.types.includes('Files') ? TAKES_FILES : TAKES_TEXT;
    if (event.defaultPrevented || (target as Element).closest?.(takes)) return;
    event.preventDefault();
    if (dataTransfer) dataTransfer.dropEffect = 'none';
  };
  window.addEventListener('dragover', refuse);
  window.addEventListener('drop', refuse);
  return () => {
    window.removeEventListener('dragover', refuse);
    window.removeEventListener('drop', refuse);
  };
}
