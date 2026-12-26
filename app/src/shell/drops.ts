import { create } from 'zustand';
import { contributions, type FileDrop } from './registry';

/** Chỗ mà trình duyệt hoặc CodeMirror tự biết chèn thứ được thả vào. */
const TAKES_TEXT = 'input, textarea, [contenteditable]';
const TAKES_FILES = '.cm-content';

/** Đi từ phần tử này sang phần tử khác cũng báo là đã rời đi, nên đợi một chút mới tin. */
const LEAVE_DELAY = 250;

/** Nơi sẽ nhận các file đang được kéo qua cửa sổ. */
export const useFileDrag = create<{ taker: FileDrop | null }>(() => ({ taker: null }));

/**
 * Thả file hay đường link trượt ra ngoài chỗ nhận thì WebKit mở nó thay cho cả app. File thì đưa cho
 * tính năng đã xin nhận, còn lại thì từ chối.
 */
export function keepDropsInside(): () => void {
  let leaving: ReturnType<typeof setTimeout> | undefined;
  // Kéo một tấm ảnh trong trang cũng mang theo file, nhưng đó không phải file từ ngoài.
  let isOurs = false;

  const aim = (taker: FileDrop | null) => {
    clearTimeout(leaving);
    if (useFileDrag.getState().taker !== taker) useFileDrag.setState({ taker });
  };
  const handle = (event: DragEvent) => {
    const { dataTransfer, target, type } = event;
    const hasFiles = dataTransfer?.types.includes('Files') ?? false;
    const own = hasFiles ? TAKES_FILES : TAKES_TEXT;
    const isTaken = event.defaultPrevented || Boolean((target as Element).closest?.(own));
    const taker =
      hasFiles && !isTaken && !isOurs
        ? (contributions('fileDrops').find(({ accepts }) => accepts()) ?? null)
        : null;
    // Hàng vừa được thả có thể đã bị vẽ lại, lúc đó `dragend` không bao giờ tới.
    if (type === 'drop') isOurs = false;
    aim(type === 'drop' ? null : taker);
    if (isTaken) return;
    event.preventDefault();
    if (!dataTransfer) return;
    dataTransfer.dropEffect = taker ? 'copy' : 'none';
    if (type === 'drop') taker?.take(dataTransfer);
  };
  const leave = () => {
    clearTimeout(leaving);
    leaving = setTimeout(() => aim(null), LEAVE_DELAY);
  };
  const begin = () => {
    isOurs = true;
  };
  const end = () => {
    isOurs = false;
  };
  const listeners = {
    dragover: handle,
    drop: handle,
    dragleave: leave,
    dragstart: begin,
    dragend: end,
  };
  for (const [name, listener] of Object.entries(listeners)) {
    window.addEventListener(name, listener as EventListener);
  }
  return () => {
    clearTimeout(leaving);
    for (const [name, listener] of Object.entries(listeners)) {
      window.removeEventListener(name, listener as EventListener);
    }
  };
}
