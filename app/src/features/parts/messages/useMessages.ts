import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { MessageFilter, MessagePage, MessageRow } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { onEngine } from '@/state/events';

export const ROW = 28;
/** Số dòng đọc dư mỗi phía, để cuộn một đoạn ngắn không phải chờ. */
const MARGIN = 100;
const MOST = 1000;
/** Trình duyệt không vẽ nổi khung cao quá chừng 33 triệu điểm ảnh, tức khoảng 1,2 triệu dòng. */
const TALLEST = 1_000_000;

export type Page = MessagePage & {
  /** Vị trí của `rows[0]`. */
  start: number;
};

/** Chỗ người dùng đang đọc khi không ở trên cùng. */
interface Anchor {
  /** Vị trí của dòng đầu tiên đang thấy. */
  position: number;
  /** `total` lúc rời đầu danh sách, để đếm tin mới. */
  seen: number;
}

/**
 * Tin của một phiên, mới nhất ở trên. Đang ở đầu danh sách thì tin mới tự hiện, đã cuộn xuống thì dòng
 * đang đọc đứng yên.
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
  /** Phần lẻ của một dòng đã cuộn qua. */
  const offset = useRef(0);
  const reading = useRef({ busy: false, again: false, alive: true });

  const visible = () => Math.ceil((box.current?.clientHeight ?? 0) / ROW) + 1;

  const covers = (page: Page) => {
    // Vừa xóa thì chỗ đang đọc có thể còn nằm ngoài danh sách mới.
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

  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` là toàn bộ những gì đang hỏi
  useEffect(() => {
    toTop();
    latest.current.data = null;
    void refresh();
  }, [key]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `refresh` đọc mọi thứ qua ref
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
  /** Số tin của danh sách đang nằm trên màn hình; `latest` có thể đã đi trước một nhịp. */
  const drawn = useRef(total);
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ chạy khi số tin đổi
  useLayoutEffect(() => {
    // Ít đi nghĩa là vừa xóa, vị trí cũ không còn ứng với tin nào.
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

  // Những dòng đang đọc vẫn có chỗ kể cả khi tin ở đó đã bị bỏ.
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
    /** Số dòng của danh sách; dòng `index` là vị trí `total - 1 - index`. */
    count: total - floor,
    at: (position: number): MessageRow | undefined => data?.rows[position - data.start],
    newer: anchor ? total - anchor.seen : 0,
    toTop,
    onScroll,
  };
}
