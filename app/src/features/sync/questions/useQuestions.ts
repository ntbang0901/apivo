import { useCallback, useEffect, useState } from 'react';
import type { QuestionView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useSync } from '../state';

/** Đọc lại sau mỗi lượt đồng bộ: máy khác có thể vừa chọn xong, hay vừa sửa thêm chính mục này. */
export function useQuestions(reveal: boolean) {
  const count = useSync(({ state }) => state?.questions ?? 0);
  const syncedAt = useSync(({ state }) => state?.syncedAt ?? 0);
  const [list, setList] = useState<QuestionView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [round, setRound] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: ba giá trị sau chỉ để biết lúc đọc lại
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
  /** Vừa trả lời xong: bỏ khỏi danh sách ngay, không đợi lượt đọc sau. */
  const drop = useCallback((id: string) => {
    setList((now) => now?.filter((one) => one.id !== id) ?? null);
    setRound((now) => now + 1);
  }, []);
  return { list, problem, reload, drop };
}
