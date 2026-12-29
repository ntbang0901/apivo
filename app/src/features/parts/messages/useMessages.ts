import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { MessageFilter, MessagePage, MessageRow } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

export const ROW = 28;
/** Extra rows read on each side, so a short scroll does not wait. */
const MARGIN = 100;
const MOST = 1000;
/** The browser cannot draw a box much over 33 million pixels tall, about 1.2 million rows. */
const TALLEST = 1_000_000;

export type Page = MessagePage & {
  /** Position of `rows[0]`. */
  start: number;
};

/** Where the user is reading when not at the top. */
interface Anchor {
  /** Position of the first visible row. */
  position: number;
  /** `total` when leaving the top of the list, to count new messages. */
  seen: number;
}

/**
 * A session's messages, newest on top. At the top of the list new messages show by themselves; scrolled down,
 * the row being read stays put.
 */
export function useMessages(
  log: string,
  filter: MessageFilter,
  box: RefObject<HTMLDivElement | null>,
) {
  const key = JSON.stringify([log, filter]);
  const [data, setData] = useState<Page | null>(null);
  const [anchor, setAnchor] = useState<Anchor | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const latest = useRef({ log, filter, key, data, anchor });
  latest.current = { log, filter, key, data, anchor };
  /** The scrolled fraction of a row. */
  const offset = useRef(0);
  const reading = useRef({ busy: false, again: false, alive: true });

  const visible = () => Math.ceil((box.current?.clientHeight ?? 0) / ROW) + 1;

  const covers = (page: Page) => {
    // Right after a delete the reading place may still be outside the new list.
    const high = Math.min(latest.current.anchor?.position ?? page.total - 1, page.total - 1);
    const low = Math.max(page.base, high - visible());
    return high < low || (page.start <= low && page.start + page.rows.length > high);
  };

  const refresh = async () => {
    const state = reading.current;
    state.again = true;
    if (state.busy) return;
    state.busy = true;
    while (state.again && state.alive) {
      state.again = false;
      const asked = latest.current;
      const top = asked.anchor?.position;
      const total = asked.data?.total ?? 0;
      const from = Math.max(0, Math.min(top ?? total, total) - visible() - MARGIN);
      const count = top === undefined ? MOST : visible() + 2 * MARGIN;
      try {
        const answer = await call('live.page', {
          log: asked.log,
          filter: asked.filter,
          from,
          count,
        });
        if (asked.key !== latest.current.key) {
          state.again = true;
          continue;
        }
        const page = { ...answer, start: Math.max(from, answer.base) };
        latest.current.data = page;
        setData(page);
        setProblem(null);
        if (!covers(page)) state.again = true;
      } catch (error) {
        setProblem(errorMessage(error));
        break;
      }
    }
    state.busy = false;
  };

  const toTop = () => {
    offset.current = 0;
    latest.current.anchor = null;
    setAnchor(null);
    if (box.current) box.current.scrollTop = 0;
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is everything being asked
  useEffect(() => {
    toTop();
    latest.current.data = null;
    void refresh();
  }, [key]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `refresh` reads everything through refs
  useEffect(() => {
    reading.current.alive = true;
    const stops = [
      onEngine('liveChanged', (event) => event.log === latest.current.log && void refresh()),
      onEngine('resync', () => void refresh()),
    ];
    return () => {
      reading.current.alive = false;
      for (const stop of stops) stop();
    };
  }, []);

  const total = data?.total ?? 0;
  /** The message count of the list on screen; `latest` may be one step ahead. */
  const drawn = useRef(total);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only runs when the count changes
  useLayoutEffect(() => {
    // Fewer means just deleted, so the old position no longer matches any message.
    if (total < drawn.current) toTop();
    else if (anchor && box.current) {
      box.current.scrollTop = (total - 1 - anchor.position) * ROW + offset.current;
    }
    drawn.current = total;
  }, [total]);

  const onScroll = () => {
    const page = latest.current.data;
    const scrolled = box.current?.scrollTop ?? 0;
    if (!page || scrolled < ROW / 2) {
      offset.current = 0;
      latest.current.anchor = null;
      setAnchor(null);
    } else {
      offset.current = scrolled % ROW;
      const position = drawn.current - 1 - Math.floor(scrolled / ROW);
      const seen = latest.current.anchor?.seen ?? drawn.current;
      latest.current.anchor = { position, seen };
      setAnchor(latest.current.anchor);
    }
    if (page && !covers(page)) void refresh();
  };

  // Rows being read keep their place even when their messages were dropped.
  const floor = data
    ? Math.max(
        total - TALLEST,
        Math.min(data.base, Math.max(0, (anchor?.position ?? total) - visible())),
      )
    : 0;
  return {
    data,
    problem,
    retry: () => void refresh(),
    /** The number of rows; row `index` is position `total - 1 - index`. */
    count: total - floor,
    at: (position: number): MessageRow | undefined => data?.rows[position - data.start],
    newer: anchor ? total - anchor.seen : 0,
    toTop,
    onScroll,
  };
}
