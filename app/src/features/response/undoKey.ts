import { useEffect } from 'react';
import { pressedKeys } from '@/shell/shortcuts';
import { isDialogOpen } from '@/ui/dialogs';
import { undoLast } from '../parts/undo';

/** Ô đang gõ chữ có phím hoàn tác của riêng nó. Vùng chữ chỉ đọc thì không. */
const isTyping = (target: Element) =>
  !!target.closest('input, textarea, [contenteditable]:not([aria-readonly="true"])');

/**
 * Xóa response hay lưu giá trị vào biến xong thì phím hoàn tác làm ngược được ngay. Chỉ nhận khi đang
 * ở khung response hoặc không ở đâu, vì khung khác có phím hoàn tác của riêng nó.
 */
export function useUndoKey(): void {
  useEffect(() => {
    const undo = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.isComposing || pressedKeys(event) !== 'Mod+Z') return;
      const target = event.target as Element;
      const isHere = target === document.body || target.closest('[data-half="response"]') !== null;
      if (!isHere || isTyping(target) || isDialogOpen()) return;
      event.preventDefault();
      void undoLast();
    };
    window.addEventListener('keydown', undo);
    return () => window.removeEventListener('keydown', undo);
  }, []);
}
