import { useCallback, useEffect, useState } from 'react';
import type { ItemFacts } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';

interface Known {
  facts: ItemFacts | null;
  problem: string | null;
}

/** What the disk and Git know about this item's file. Rereads when the file changes. */
export function useFacts(id: string): Known {
  const [known, setKnown] = useState<Known>({ facts: null, problem: null });
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision);
  const read = useCallback(() => {
    call('item.facts', { id }).then(
      (facts) => setKnown({ facts, problem: null }),
      (error) => setKnown({ facts: null, problem: errorMessage(error) }),
    );
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: after saving the file is different
  useEffect(read, [read, revision]);
  useEffect(() => {
    const stops = [onEngine('itemsChanged', read), onEngine('resync', read)];
    // A commit changes no file, so nobody reports it. The user commits in another window and comes back here.
    window.addEventListener('focus', read);
    return () => {
      window.removeEventListener('focus', read);
      for (const stop of stops) stop();
    };
  }, [read]);
  return known;
}
