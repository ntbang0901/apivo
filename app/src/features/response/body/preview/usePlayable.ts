import { useEffect, useRef, useState } from 'react';

/**
 * Trình phát của WebKitGTK là GStreamer, và nó chỉ mở được địa chỉ của web chứ không mở được địa chỉ
 * riêng của app. Trên Linux phải đọc cả file vào trang rồi mới đưa cho nó.
 */
const needsReading = (url: string) =>
  url.startsWith('s1blob:') && /Linux/.test(navigator.userAgent);

/** Địa chỉ đưa được cho thẻ phát tiếng và phim. Trống khi còn đang đọc. */
export function usePlayable(url: string, onFail: () => void): string | undefined {
  const [read, setRead] = useState<string>();
  const fail = useRef(onFail);
  fail.current = onFail;
  const isDirect = !needsReading(url);
  useEffect(() => {
    if (isDirect) return;
    const stopping = new AbortController();
    let made: string | undefined;
    const open = async () => {
      const response = await fetch(url, { signal: stopping.signal });
      if (!response.ok) throw new Error(String(response.status));
      const file = await response.blob();
      if (stopping.signal.aborted) return;
      made = URL.createObjectURL(file);
      setRead(made);
    };
    open().catch(() => {
      if (!stopping.signal.aborted) fail.current();
    });
    return () => {
      stopping.abort();
      if (made) URL.revokeObjectURL(made);
      setRead(undefined);
    };
  }, [url, isDirect]);
  return isDirect ? url : read;
}
