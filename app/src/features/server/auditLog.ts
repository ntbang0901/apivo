import { use, useEffect, useRef, useState } from 'react';
import type { AuditFilter, AuditLine } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useHeld } from '@/state/held';
import { SignedAs } from './remote';

interface Read {
  /** The server and the filter these lines answer. */
  key: string;
  lines: AuditLine[];
  /** Where the next page starts. `null` at the end of the log. */
  next: number | null;
}

/** The newest page on top of what was read below it, so reading again does not throw the reader back up. */
export function onTop(old: Read | null, page: Read): Read {
  const last = page.lines.at(-1)?.seq;
  if (old?.key !== page.key || last === undefined) return page;
  // Without a line in both there may be some between them that nobody has read.
  if (!old.lines.some((line) => line.seq === last)) return page;
  const below = old.lines.filter((line) => line.seq < last);
  return below.length ? { ...page, lines: [...page.lines, ...below], next: old.next } : page;
}

/**
 * Pages of the log, newest first, growing as the reader scrolls. The lines of the earlier filter stay until
 * those of a new one are here.
 */
export function useLog(server: string, filter: AuditFilter) {
  const key = JSON.stringify({ server, filter });
  const [log, hold] = useHeld<Read | null>('audit log', null, use(SignedAs));
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(true);
  const turn = useRef(0);
  const read = async (before?: number) => {
    const mine = before === undefined ? ++turn.current : turn.current;
    setBusy(true);
    try {
      const page = await call('remote.audit', { server, filter: JSON.parse(key).filter, before });
      if (mine !== turn.current) return;
      setProblem(null);
      hold((old) =>
        before !== undefined && old
          ? { key, lines: [...old.lines, ...page.lines], next: page.next }
          : onTop(old, { key, ...page }),
      );
    } catch (error) {
      if (mine !== turn.current) return;
      setProblem(errorMessage(error));
      // Lines of another filter must not pass for the answer to this one.
      hold((old) => (old?.key === key ? old : null));
    }
    setBusy(false);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new filter reads from the top
  useEffect(() => {
    void read();
    return () => {
      turn.current++;
    };
  }, [key]);
  const isStale = log !== null && log.key !== key;
  const next = log?.next ?? null;
  return {
    log,
    /** The lines on screen are of the filter before this one. */
    isStale,
    problem,
    busy,
    again: () => read(),
    more: next !== null && !busy && !isStale ? () => void read(next) : null,
  };
}
