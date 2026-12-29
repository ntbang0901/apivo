import { useEffect, useState } from 'react';
import type { TrashItem } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

interface Trash {
  /** Latest deleted first. `null` until first read. */
  items: TrashItem[] | null;
  problem: string | null;
}

/** The trash of every workspace, always matching the machine whichever window changed it. */
export function useTrash(): Trash & { reload: () => void } {
  const [trash, setTrash] = useState<Trash>({ items: null, problem: null });
  const [turn, setTurn] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `turn` means read again
  useEffect(() => {
    let isStale = false;
    call('trash.list').then(
      (items) => !isStale && setTrash({ items, problem: null }),
      (error) => !isStale && setTrash({ items: null, problem: errorMessage(error) }),
    );
    return () => {
      isStale = true;
    };
  }, [turn]);
  useEffect(() => {
    const reload = () => setTurn((turn) => turn + 1);
    // Changing the retention days in Settings changes when everything is purged.
    const stops = [
      onEngine('trashChanged', reload),
      onEngine('settingsChanged', reload),
      onEngine('resync', reload),
    ];
    return () => {
      for (const stop of stops) stop();
    };
  }, []);
  return { ...trash, reload: () => setTurn(turn + 1) };
}
