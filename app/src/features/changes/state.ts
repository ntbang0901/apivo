import { create } from 'zustand';
import { useHistoryStamp } from '@/features/parts/historyStamp';
import { onEngine } from '@/state/events';

/** Increments whenever a file in the workspace changes. */
const useEdits = create<{ at: number }>(() => ({ at: 0 }));
const bump = () => useEdits.setState(({ at }) => ({ at: at + 1 }));

let watching = false;

export function watchChanges(): void {
  if (watching) return;
  watching = true;
  onEngine('itemsChanged', bump);
  onEngine('workspaceChanged', bump);
  window.addEventListener('focus', bump);
}

/** Changes when the history may differ, to read it again. */
export function useStamp(): string {
  const edits = useEdits((state) => state.at);
  const moved = useHistoryStamp((state) => state.at);
  return `${edits} ${moved}`;
}
