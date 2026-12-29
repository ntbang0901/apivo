import { useEffect, useState } from 'react';
import { create } from 'zustand';
import type { Compose, TokenStatus } from '@/engine/api';
import { call, currentWorkspace, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

/** Bumping it makes every place asking which token there is ask again. */
export const useTokenVersion = create<{ version: number }>(() => ({ version: 0 }));
const refresh = () => useTokenVersion.setState(({ version }) => ({ version: version + 1 }));
onEngine('tokensChanged', refresh);
onEngine('valuesChanged', refresh);
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

/** Waits for the user to stop typing. */
const PAUSE = 250;

interface Known {
  /** `null` until the first answer. */
  status: TokenStatus | null;
  problem: string | null;
}

/** Which token this place has. While asking again it still returns the previous answer. */
export function useTokenStatus(request: Compose): Known {
  const version = useTokenVersion((state) => state.version);
  const asked = JSON.stringify(request);
  const [known, setKnown] = useState<Known>({ status: null, problem: null });
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means ask again
  useEffect(() => {
    let isStale = false;
    const workspace = currentWorkspace();
    const timer = setTimeout(() => {
      call('token.status', { request: JSON.parse(asked) }).then(
        (status) => !isStale && setKnown({ status, problem: null }),
        (error) => {
          if (!isStale && workspace === currentWorkspace())
            setKnown({ status: null, problem: errorMessage(error) });
        },
      );
    }, PAUSE);
    return () => {
      isStale = true;
      clearTimeout(timer);
    };
  }, [asked, version]);
  return known;
}
