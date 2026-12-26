import { useEffect, useRef, useState } from 'react';
import { errorMessage } from '@/engine/client';

interface Loaded<T> {
  /** `null` khi chưa đọc xong. */
  value: T | null;
  problem: string | null;
}

/**
 * Đọc lại mỗi khi `key` đổi, `null` là không đọc gì. Trong lúc đọc lần sau thì chưa có giá trị, và
 * câu trả lời tới trễ của lần trước bị bỏ. `wait` là số ms `key` phải đứng yên rồi mới đọc.
 */
export function useLoaded<T>(key: string | null, load: () => Promise<T>, wait = 0): Loaded<T> {
  const latest = useRef({ load, wait });
  latest.current = { load, wait };
  const [answer, setAnswer] = useState<(Loaded<T> & { key: string }) | null>(null);
  useEffect(() => {
    if (key === null) return;
    let isStale = false;
    const answered = (loaded: Loaded<T>) => !isStale && setAnswer({ key, ...loaded });
    const read = () =>
      latest.current.load().then(
        (value) => answered({ value, problem: null }),
        (error) => answered({ value: null, problem: errorMessage(error) }),
      );
    let timer: ReturnType<typeof setTimeout> | undefined;
    if (latest.current.wait) timer = setTimeout(read, latest.current.wait);
    else void read();
    return () => {
      isStale = true;
      clearTimeout(timer);
    };
  }, [key]);
  return answer?.key === key ? answer : { value: null, problem: null };
}

/** Lâu hơn chừng này thì phải cho người dùng biết là đang làm. */
const SLOW = 200;

/** Như `useLoaded`, nhưng giá trị cũ còn lại cho tới khi có giá trị mới, để màn hình không nháy. */
export function useRefreshed<T>(
  key: string | null,
  load: () => Promise<T>,
  wait = 0,
): Loaded<T> & { isSlow: boolean } {
  const { value, problem } = useLoaded(key, load, wait);
  const kept = useRef<T | null>(null);
  const isWaiting = key !== null && value === null && !problem;
  if (!isWaiting) kept.current = value;
  const [isSlow, setSlow] = useState(false);
  useEffect(() => {
    if (!isWaiting) return;
    const timer = setTimeout(() => setSlow(true), SLOW);
    return () => {
      clearTimeout(timer);
      setSlow(false);
    };
  }, [isWaiting]);
  return { value: value ?? kept.current, problem, isSlow };
}
