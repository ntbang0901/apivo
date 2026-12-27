import { useEffect, useRef } from 'react';

/**
 * Đọc lại mỗi khi `version` đổi. Nguồn đổi nhanh hơn một lượt đọc thì lượt đang chạy vẫn được làm cho
 * xong rồi mới đọc tiếp, nên màn hình không đứng yên. `key` đổi thì bỏ lượt cũ.
 */
export function useReread(
  key: string,
  version: number | string | undefined,
  read: (isGone: () => boolean) => Promise<void>,
): void {
  const latest = useRef({ version, read });
  latest.current = { version, read };
  const wake = useRef(() => {});
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` là toàn bộ những gì đang đọc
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
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` chỉ báo là có gì mới
  useEffect(() => wake.current(), [version]);
}
