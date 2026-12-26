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
  target: string;
  secrets: boolean;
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
        const params = { request, target, options: options ?? {}, resolve, secrets };
        const view = await call('snippet.create', params);
        if (stale) return;
        setShown({ ...view, target, secrets });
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
    shown: shown?.secrets && !secrets ? null : shown,
    problem,
    retry: () => setAttempt((count) => count + 1),
  };
}
