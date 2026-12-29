import { useCallback, useEffect, useState } from 'react';
import type { QuestionView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useSync } from '../state';

/** Reads again after every sync round: another machine may just have answered, or edited this item again. */
export function useQuestions(reveal: boolean) {
  const count = useSync(({ state }) => state?.questions ?? 0);
  const syncedAt = useSync(({ state }) => state?.syncedAt ?? 0);
  const [list, setList] = useState<QuestionView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: the last three values only say when to read again
  useEffect(() => {
    let stale = false;
    call('sync.questions', { reveal })
      .then((found) => {
        if (stale) return;
        setList(found);
        setProblem(null);
      })
      .catch((error) => !stale && setProblem(errorMessage(error)));
    return () => {
      stale = true;
    };
  }, [reveal, count, syncedAt, round]);
  const reload = useCallback(() => setRound((now) => now + 1), []);
  /** Just answered: drop it from the list at once, without waiting for the next read. */
  const drop = useCallback((id: string) => {
    setList((now) => now?.filter((one) => one.id !== id) ?? null);
    setRound((now) => now + 1);
  }, []);
  return { list, problem, reload, drop };
}
