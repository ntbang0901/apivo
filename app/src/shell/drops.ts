import { create } from 'zustand';
import { contributions, type FileDrop } from './registry';

/** Places where the browser or CodeMirror knows how to insert what is dropped. */
const TAKES_TEXT = 'input, textarea, [contenteditable]';
const TAKES_FILES = '.cm-content';

/** Moving between elements also reports leaving, so wait a moment before believing it. */
const LEAVE_DELAY = 250;

/** Where files being dragged over the window will go. */
export const useFileDrag = create<{ taker: FileDrop | null }>(() => ({ taker: null }));

/**
 * A file or link dropped outside a target makes WebKit open it in place of the whole app. Files go to the
 * feature that asked, the rest are refused.
 */
export function keepDropsInside(): () => void {
  let leaving: ReturnType<typeof setTimeout> | undefined;
  // Dragging a picture in the page also carries a file, but not an outside one.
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
    // The row just dropped may have been redrawn, and then `dragend` never arrives.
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
