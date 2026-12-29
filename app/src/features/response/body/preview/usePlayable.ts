import { useEffect, useRef, useState } from 'react';

/**
 * WebKitGTK plays through GStreamer, which only opens web addresses, not the app's own. On Linux the whole
 * file has to be read into the page before handing it over.
 */
const needsReading = (url: string) =>
  url.startsWith('s1blob:') && /Linux/.test(navigator.userAgent);

/** The address for audio and video elements. Empty while still reading. */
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
