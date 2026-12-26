import { useCallback, useEffect, useState } from 'react';
import type { ItemFacts } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useDocs } from '@/state/docs';
import { onEngine } from '@/state/events';

interface Known {
  facts: ItemFacts | null;
  problem: string | null;
}

/** Những gì đĩa và Git biết về file của phần tử này. Tự đọc lại khi file đổi. */
export function useFacts(id: string): Known {
  const [known, setKnown] = useState<Known>({ facts: null, problem: null });
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision);
  const read = useCallback(() => {
    call('item.facts', { id }).then(
      (facts) => setKnown({ facts, problem: null }),
      (error) => setKnown({ facts: null, problem: errorMessage(error) }),
    );
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: lưu xong là file đã khác
  useEffect(read, [read, revision]);
  useEffect(() => {
    const stops = [onEngine('itemsChanged', read), onEngine('resync', read)];
    // Commit không đổi file nên không ai báo. Người dùng commit ở cửa sổ khác rồi mới quay lại đây.
    window.addEventListener('focus', read);
    return () => {
      window.removeEventListener('focus', read);
      for (const stop of stops) stop();
    };
  }, [read]);
  return known;
}
