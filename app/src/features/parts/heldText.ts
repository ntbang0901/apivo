import { useEffect, useRef, useState } from 'react';
import { writeLater, writeSoon } from '@/state/later';

/**
 * Long enough not to store half-typed text. Leaving the field, switching workspace, reloading or closing
 * stores at once.
 */
const HOLD = 60_000;

/**
 * The text of a field that stores itself on leaving. A field removed without losing focus, for example when a
 * tab is closed by shortcut, still stores its text. `key` names the write, see `writeLater`.
 */
export function useHeldText(key: string, save: (text: string) => Promise<unknown>) {
  const [draft, setDraft] = useState<string | null>(null);
  const last = useRef(save);
  last.current = save;
  const now = useRef(key);
  now.current = key;
  useEffect(() => () => writeSoon(now.current), []);
  const type = (text: string) => {
    setDraft(text);
    // Variable values: a send reads them, and `save` must reject when it could not store one.
    writeLater(key, HOLD, () => last.current(text), { isSent: true });
  };
  return { draft, setDraft, type, keep: () => writeSoon(key) };
}
