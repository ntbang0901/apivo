import { useCallback, useEffect, useRef, useState } from 'react';
import type { CallFilter, CallRecord } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

const PAGE = 200;
/** Nhịp đọc lại nhật ký của mock không báo tin được cho app. */
const POLL = 1000;

interface Calls {
  rows: CallRecord[];
  more: boolean;
  problem: string | null;
  /** Đã đọc xong lần đầu. */
  isReady: boolean;
  /** Số lời gọi tới trong lúc người dùng đang xem dòng cũ. */
  waiting: number;
  older: () => void;
  latest: () => void;
}

/**
 * Nhật ký của một lần chạy, mới nhất đứng trước. Đang đọc dòng cũ (`holding`) thì dòng mới không chen
 * vào, để danh sách không trôi dưới tay. `polled` là lần chạy của chương trình khác, phải tự hỏi lại.
 */
export function useCalls(
  run: number | null,
  filter: CallFilter,
  holding: boolean,
  polled = false,
): Calls {
  const [rows, setRows] = useState<CallRecord[]>([]);
  const [more, setMore] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [isReady, setReady] = useState(false);
  const [waiting, setWaiting] = useState(0);
  const latestAsk = useRef(0);
  const key = JSON.stringify([run, filter]);
  const state = useRef({ holding, rows });
  state.current = { holding, rows };

  const read = useCallback(
    async (before: number | null) => {
      const [wanted, chosen] = JSON.parse(key) as [number | null, CallFilter];
      if (wanted === null) return;
      const ask = ++latestAsk.current;
      try {
        const page = await call('mock.calls', {
          run: wanted,
          filter: chosen,
          before,
          limit: PAGE,
        });
        if (ask !== latestAsk.current) return;
        setRows((old) => (before === null ? page.rows : [...old, ...page.rows]));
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

  // Tự cuộn về đầu chứ không bấm nút thì các dòng đã giữ lại vẫn phải hiện ra.
  useEffect(() => {
    if (!holding && waiting > 0) void read(null);
  }, [holding, waiting, read]);

  useEffect(() => {
    const filtered = Object.values(filter).some((value) => value !== null && value !== '');
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = onEngine('mockCalls', (event) => {
      if (event.run !== run) return;
      if (state.current.holding) {
        setWaiting((old) => old + Math.max(event.rows.length, 1));
      } else if (filtered || !event.rows.length) {
        // Có lọc hay quá nhiều dòng thì đọc lại, gom vài đợt làm một.
        timer ??= setTimeout(() => {
          timer = undefined;
          void read(null);
        }, 300);
      } else {
        const known = new Set(state.current.rows.map((row) => row.seq));
        const fresh = event.rows.filter((row) => !known.has(row.seq)).toReversed();
        setRows((old) => [...fresh, ...old]);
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
