import { useEffect, useRef, useState } from 'react';
import type { Compose, JsonValue, SnippetView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';

/** Đợi người dùng ngừng gõ. Đổi ngôn ngữ hay cách viết thì không cần đợi. */
const DELAY = 200;

export interface Wanted {
  target: string;
  options: Record<string, JsonValue> | undefined;
  resolve: boolean;
  secrets: boolean;
}

interface Shown extends SnippetView {
  request: Compose;
  wanted: Wanted;
}

const isSame = (a: Wanted, b: Wanted) =>
  a.target === b.target &&
  a.options === b.options &&
  a.resolve === b.resolve &&
  a.secrets === b.secrets;

async function write(request: Compose, wanted: Wanted): Promise<Shown> {
  const params = { request, ...wanted, options: wanted.options ?? {} };
  return { ...(await call('snippet.create', params)), request, wanted };
}

/** Code của `request`. Trong lúc đợi bản mới thì giữ bản cũ. */
export function useSnippet(request: Compose | null, wanted: Wanted) {
  const { target, options, resolve, secrets } = wanted;
  const [shown, setShown] = useState<Shown | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const last = useRef<Compose | null>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `attempt` đổi nghĩa là phải thử lại
  useEffect(() => {
    if (!request) return;
    let stale = false;
    const isTyping = last.current !== null && last.current !== request;
    last.current = request;
    const load = async () => {
      try {
        const next = await write(request, { target, options, resolve, secrets });
        if (stale) return;
        setShown(next);
        setProblem(null);
      } catch (error) {
        if (!stale) setProblem(errorMessage(error));
      }
    };
    const timer = setTimeout(load, isTyping ? DELAY : 0);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [request, target, options, resolve, secrets, attempt]);
  return {
    // Vừa tắt bí mật thì không để bản cũ còn bí mật nằm lại dù chỉ một lúc.
    shown: shown?.wanted.secrets && !secrets ? null : shown,
    problem,
    retry: () => setAttempt((count) => count + 1),
    /** Bản đúng với lựa chọn lúc gọi, kể cả khi bản đang hiện còn cũ. */
    latest: async (): Promise<SnippetView | null> => {
      if (shown && shown.request === request && isSame(shown.wanted, wanted)) return shown;
      return request && write(request, wanted);
    },
  };
}
