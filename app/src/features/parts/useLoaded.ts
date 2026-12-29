import { useEffect, useRef, useState } from 'react';
import { errorMessage } from '@/engine/client';

interface Loaded<T> {
  /** `null` while unread. */
  value: T | null;
  problem: string | null;
}

/**
 * Reads again when `key` changes, `null` reads nothing. During the next read there is no value, and late
 * answers of the previous one are dropped. `wait` is the ms `key` must hold still before reading.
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

/** Longer than this the user has to be told something is happening. */
const SLOW = 200;

/** Like `useLoaded`, but keeps the old value until there is a new one, so the screen does not flash. */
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
