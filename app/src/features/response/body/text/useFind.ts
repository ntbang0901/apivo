import type { EditorView } from '@codemirror/view';
import { type RefObject, useCallback, useEffect, useRef, useState } from 'react';
import { t } from '@/i18n';
import type { BodyText } from '../bodyText';
import { type Found, nearest, type Query } from './find';
import { Reader, TooSlow } from './reader';
import { reveal, setMarks, setOutline } from './viewer';

export interface Finding {
  found: Found | null;
  current: number;
  problem: string | null;
  /** Đi tới kết quả kế tiếp hoặc trước đó, hết thì quay lại đầu. */
  go: (step: 1 | -1) => void;
}

/** Người dùng gõ nhanh thì chỉ tìm chữ cuối cùng. */
const TYPING = 100;

/** Tìm trong những phần đang hiện, và tính dáng thụt vào của chúng để gấp mở được. */
export function useFind(
  view: RefObject<EditorView | null>,
  text: BodyText,
  shown: number,
  /** Khung chữ đã có đủ những phần cần hiện. */
  isReady: boolean,
  query: Query | null,
): Finding {
  const reader = useRef<Reader | null>(null);
  const [loaded, setLoaded] = useState<Reader | null>(null);
  const [state, setState] = useState<Omit<Finding, 'go'>>(NOTHING);
  const current = useRef(state);
  current.current = state;

  useEffect(() => {
    if (!isReady) return;
    let stale = false;
    void text.first(shown).then((parts) => {
      if (stale) return;
      const next = new Reader(parts);
      reader.current = next;
      setLoaded(next);
      next.outline().then(
        (outline) => !stale && view.current?.dispatch({ effects: setOutline.of(outline) }),
        () => {},
      );
    });
    return () => {
      stale = true;
      reader.current?.close();
      reader.current = null;
      setLoaded(null);
    };
  }, [text, shown, isReady, view]);

  const show = useCallback(
    (found: Found, index: number) => {
      const now = view.current;
      if (!now) return;
      now.dispatch({ effects: setMarks.of({ found, current: index }) });
      const from = found.starts[index];
      if (from !== undefined) reveal(now, from, found.ends[index] ?? from);
      setState({ found, current: index, problem: null });
    },
    [view],
  );

  useEffect(() => {
    const clear = (problem: string | null = null) => {
      view.current?.dispatch({ effects: setMarks.of({ found: null, current: -1 }) });
      setState({ ...NOTHING, problem });
    };
    if (!query?.text) {
      if (current.current !== NOTHING) clear();
      return;
    }
    if (!loaded) return;
    let stale = false;
    const timer = setTimeout(() => {
      loaded.find(query).then(
        (found) => {
          const at = view.current?.state.selection.main.from ?? 0;
          if (!stale) show(found, found.starts.length ? nearest(found.starts, at) : -1);
        },
        (error) => {
          if (stale) return;
          clear(
            error instanceof TooSlow
              ? t('Biểu thức này chạy quá lâu nên đã bị dừng')
              : t('Biểu thức chính quy viết sai'),
          );
        },
      );
    }, TYPING);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [loaded, query, show, view]);

  const go = useCallback(
    (step: 1 | -1) => {
      const { found, current: index } = current.current;
      const count = found?.starts.length;
      if (found && count) show(found, (index + step + count) % count);
    },
    [show],
  );
  return { ...state, go };
}

const NOTHING = { found: null, current: -1, problem: null };
