import { useEffect, useRef } from 'react';

/**
 * Reads again whenever `version` changes. If the source changes faster than a read, the running one is
 * finished before the next, so the screen does not stand still. A new `key` drops the old read.
 */
export function useReread(
  key: string,
  version: number | string | undefined,
  read: (isGone: () => boolean) => Promise<void>,
): void {
  const latest = useRef({ version, read });
  latest.current = { version, read };
  const wake = useRef(() => {});
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is everything being read
  useEffect(() => {
    let isGone = false;
    let isReading = false;
    let last: { version: typeof version } | null = null;
    const run = async () => {
      if (isReading) return;
      isReading = true;
      while (!isGone && (!last || last.version !== latest.current.version)) {
        last = { version: latest.current.version };
        await latest.current.read(() => isGone);
      }
      isReading = false;
    };
    wake.current = () => void run();
    wake.current();
    return () => {
      isGone = true;
    };
  }, [key]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` only announces something new
  useEffect(() => wake.current(), [version]);
}
