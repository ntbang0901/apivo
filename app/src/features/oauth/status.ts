import { useEffect, useState } from 'react';
import { create } from 'zustand';
import type { Compose, TokenStatus } from '@/engine/api';
import { call, currentWorkspace, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

/** Tăng lên thì mọi nơi đang hỏi có token nào phải hỏi lại. */
export const useTokenVersion = create<{ version: number }>(() => ({ version: 0 }));
const refresh = () => useTokenVersion.setState(({ version }) => ({ version: version + 1 }));
onEngine('tokensChanged', refresh);
onEngine('valuesChanged', refresh);
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

/** Chờ người dùng ngừng gõ. */
const PAUSE = 250;

interface Known {
  /** `null` khi chưa hỏi xong lần đầu. */
  status: TokenStatus | null;
  problem: string | null;
}

/** Nơi này đang có token nào. Trong lúc hỏi lại thì vẫn trả về câu trả lời trước. */
export function useTokenStatus(request: Compose): Known {
  const version = useTokenVersion((state) => state.version);
  const asked = JSON.stringify(request);
  const [known, setKnown] = useState<Known>({ status: null, problem: null });
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải hỏi lại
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
