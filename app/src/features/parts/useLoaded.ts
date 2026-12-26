import { useEffect, useRef, useState } from 'react';
import { errorMessage } from '@/engine/client';

interface Loaded<T> {
  /** `null` khi chưa đọc xong. */
  value: T | null;
  problem: string | null;
}

/**
 * Đọc lại mỗi khi `key` đổi, `null` là không đọc gì. Trong lúc đọc lần sau thì chưa có giá trị, và
 * câu trả lời tới trễ của lần trước bị bỏ.
 */
export function useLoaded<T>(key: string | null, load: () => Promise<T>): Loaded<T> {
  const latest = useRef(load);
  latest.current = load;
  const [answer, setAnswer] = useState<(Loaded<T> & { key: string }) | null>(null);
  useEffect(() => {
    if (key === null) return;
    let isStale = false;
    const answered = (loaded: Loaded<T>) => !isStale && setAnswer({ key, ...loaded });
    latest.current().then(
      (value) => answered({ value, problem: null }),
      (error) => answered({ value: null, problem: errorMessage(error) }),
    );
    return () => {
      isStale = true;
    };
  }, [key]);
  return answer?.key === key ? answer : { value: null, problem: null };
}
