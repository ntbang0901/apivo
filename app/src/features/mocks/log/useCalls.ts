import { useCallback, useEffect, useRef, useState } from 'react';
import type { CallRecord } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';
import { type LogFilter, NO_FILTER } from './Filters';

const PAGE = 200;
/** How often the log of a mock that cannot notify the app is reread. */
const POLL = 1000;
const MINUTE = 60_000;
/** A list open all day keeps only this many rows; older ones are read again when scrolled to. */
const KEPT = 5000;

/** Newest first, one row per call. A slow call finishes after calls that arrived later. */
function merged(some: CallRecord[], others: CallRecord[]): CallRecord[] {
  const bySeq = new Map([...others, ...some].map((row) => [row.seq, row]));
  return [...bySeq.values()].sort((a, b) => b.seq - a.seq);
}

interface Calls {
  rows: CallRecord[];
  more: boolean;
  problem: string | null;
  /** The first read is done. */
  isReady: boolean;
  /** Calls that arrived while the user was looking at older rows. */
  waiting: number;
  older: () => void;
  latest: () => void;
}

/**
 * A run's log, newest first. While reading older rows (`holding`) new rows do not push in, so the list does
 * not drift underhand. `polled` is another program's run, which has to be asked again.
 */
export function useCalls(
  run: number | null,
  filter: LogFilter,
  holding: boolean,
  polled = false,
): Calls {
  const [rows, setRows] = useState<CallRecord[]>([]);
  const [more, setMore] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [isReady, setReady] = useState(false);
  const [waiting, setWaiting] = useState(0);
  const latestAsk = useRef(0);
  /** Rows that arrive during a read may not be on the page being read. */
  const arrived = useRef<CallRecord[]>([]);
  const key = JSON.stringify([run, filter]);
  const state = useRef({ holding, rows });
  state.current = { holding, rows };

  const read = useCallback(
    async (before: number | null) => {
      const [wanted, chosen] = JSON.parse(key) as [number | null, LogFilter];
      if (wanted === null) return;
      const ask = ++latestAsk.current;
      const { minutes, ...others } = chosen;
      const since = minutes === undefined ? null : Date.now() - minutes * MINUTE;
      if (before === null) arrived.current = [];
      try {
        const page = await call('mock.calls', {
          run: wanted,
          filter: { ...others, since, until: null },
          before,
          limit: PAGE,
        });
        if (ask !== latestAsk.current) return;
        setRows((old) => merged(before === null ? arrived.current : old, page.rows));
        setMore(page.more);
        setProblem(null);
        if (before === null) setWaiting(0);
      } catch (error) {
        if (ask === latestAsk.current) setProblem(errorMessage(error));
      }
      setReady(true);
    },
    [key],
  );

  useEffect(() => {
    setRows([]);
    setReady(false);
    setWaiting(0);
    void read(null);
  }, [read]);

  // Scrolling to the top without pressing the button still has to show the held rows.
  useEffect(() => {
    if (!holding && waiting > 0) void read(null);
  }, [holding, waiting, read]);

  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = onEngine('mockCalls', (event) => {
      if (event.run !== run) return;
      if (state.current.holding) {
        setWaiting((old) => old + Math.max(event.rows.length, 1));
      } else if (filter !== NO_FILTER || !event.rows.length) {
        // With filters or too many rows, reread, merging several batches into one.
        timer ??= setTimeout(() => {
          timer = undefined;
          void read(null);
        }, 300);
      } else {
        arrived.current = merged(event.rows, arrived.current).slice(0, KEPT);
        setRows((old) => merged(event.rows, old).slice(0, KEPT));
        if (state.current.rows.length + event.rows.length > KEPT) setMore(true);
      }
    });
    return () => {
      stop();
      clearTimeout(timer);
    };
  }, [run, filter, read]);

  useEffect(() => {
    if (!polled || holding) return;
    const timer = setInterval(() => void read(null), POLL);
    return () => clearInterval(timer);
  }, [polled, holding, read]);

  return {
    rows,
    more,
    problem,
    isReady,
    waiting,
    older: () => {
      const last = state.current.rows.at(-1);
      if (last) void read(last.seq);
    },
    latest: () => void read(null),
  };
}
