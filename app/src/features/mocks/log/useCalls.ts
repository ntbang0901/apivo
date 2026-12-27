import { useCallback, useEffect, useRef, useState } from 'react';
import type { CallRecord } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';
import { type LogFilter, NO_FILTER } from './Filters';

const PAGE = 200;
/** Nhịp đọc lại nhật ký của mock không báo tin được cho app. */
const POLL = 1000;
const MINUTE = 60_000;
/** Danh sách mở cả ngày chỉ giữ chừng này dòng, dòng cũ hơn đọc lại khi cuộn tới. */
const KEPT = 5000;

/** Mới nhất đứng trước, mỗi lời gọi một dòng. Lời gọi chậm xong sau lời gọi tới sau nó. */
function merged(some: CallRecord[], others: CallRecord[]): CallRecord[] {
  const bySeq = new Map([...others, ...some].map((row) => [row.seq, row]));
  return [...bySeq.values()].sort((a, b) => b.seq - a.seq);
}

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
  /** Dòng tới trong lúc đang đọc, trang đang đọc có thể chưa có chúng. */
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

  // Tự cuộn về đầu chứ không bấm nút thì các dòng đã giữ lại vẫn phải hiện ra.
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
        // Có lọc hay quá nhiều dòng thì đọc lại, gom vài đợt làm một.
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
