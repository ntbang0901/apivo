import { useEffect } from 'react';
import { pressedKeys } from '@/shell/shortcuts';
import { isDialogOpen } from '@/ui/dialogs';
import { undoLast } from '../parts/undo';

/** A field being typed has its own undo key. A read-only text area does not. */
const isTyping = (target: Element) =>
  !!target.closest('input, textarea, [contenteditable]:not([aria-readonly="true"])');

/**
 * After clearing a response or saving a value into a variable, the undo key reverses it at once. Only taken
 * in the response pane or nowhere, since other panes have their own undo key.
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
