import { EditorSelection } from '@codemirror/state';
import type { EditorView } from '@codemirror/view';
import { type RefObject, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { Finder } from '@/editor/find/FindBox';
import { remember, useKept } from '@/editor/find/kept';
import { MOST } from '@/editor/find/matches';
import { ruler } from '@/editor/find/ruler';
import { setZone, type Zone, zone } from '@/editor/find/zone';
import { t } from '@/i18n';
import type { BodyText } from '../bodyText';
import { type Found, nearest, type Query } from './find';
import { Reader, TooSlow } from './reader';
import { reveal, setMarks, setOutline } from './viewer';

/** Người dùng gõ nhanh thì chỉ tìm chữ cuối cùng. */
const TYPING = 100;

interface Options {
  /** Khung chữ đã có đủ những phần cần hiện. */
  isReady: boolean;
  open: boolean;
  /** Chữ là JSON đủ nhỏ để tìm riêng tên trường, giá trị. */
  json: boolean;
  onClose: () => void;
}

interface State {
  found: Found | null;
  current: number;
  problem: Finder['problem'];
}

const NOTHING: State = { found: null, current: -1, problem: null };

/** Tìm trong những phần đang hiện, và tính dáng thụt vào của chúng để gấp mở được. */
export function useFind(
  view: RefObject<EditorView | null>,
  text: BodyText,
  shown: number,
  { isReady, open, json, onClose }: Options,
): Finder {
  const reader = useRef<Reader | null>(null);
  const [loaded, setLoaded] = useState<Reader | null>(null);
  const [state, setState] = useState(NOTHING);
  const [limit, setLimit] = useState<Zone | null>(null);
  const current = useRef(state);
  current.current = state;
  const search = useKept((kept) => kept.search);
  const matchCase = useKept((kept) => kept.caseSensitive);
  const wholeWord = useKept((kept) => kept.wholeWord);
  const regexp = useKept((kept) => kept.regexp);
  const role = useKept((kept) => (json ? kept.role : 'all'));
  const query = useMemo<Query | null>(
    () => (open && search ? { text: search, matchCase, wholeWord, regexp, role } : null),
    [open, search, matchCase, wholeWord, regexp, role],
  );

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

  const mark = useCallback(
    (found: Found | null, index: number) => {
      const now = view.current;
      if (!now) return;
      now.dispatch({ effects: setMarks.of({ found, current: index }) });
      now.plugin(ruler)?.show(found?.starts ?? [], found?.ends ?? [], index);
    },
    [view],
  );
  const show = useCallback(
    (found: Found, index: number) => {
      const now = view.current;
      if (!now) return;
      mark(found, index);
      const from = found.starts[index];
      if (from !== undefined) reveal(now, from, found.ends[index] ?? from);
      setState({ found, current: index, problem: null });
    },
    [view, mark],
  );

  /** Đặt hay bỏ vùng đang giới hạn, cả phần tô trên chữ. */
  const narrow = useCallback(
    (next: Zone | null) => {
      if (view.current?.state.field(zone, false) !== undefined) {
        view.current.dispatch({ effects: setZone.of(next) });
      }
      setLimit(next);
    },
    [view],
  );

  // Vừa mở mà đang bôi đen vài chữ thì tìm chữ đó, bôi đen nhiều dòng thì tìm trong mấy dòng đó.
  useEffect(() => {
    const now = view.current;
    if (!open || !now) return;
    const { from, to } = now.state.selection.main;
    const { doc } = now.state;
    const selected = now.state.sliceDoc(from, to);
    if (doc.lineAt(from).number !== doc.lineAt(to).number) narrow({ from, to });
    else if (selected && selected.length <= 200) {
      useKept.setState({ search: selected, regexp: false });
    }
    return () => narrow(null);
  }, [open, view, narrow]);

  useEffect(() => {
    const clear = (problem: State['problem'] = null) => {
      mark(null, -1);
      setState({ ...NOTHING, problem });
    };
    if (!query) {
      if (current.current !== NOTHING) clear();
      return;
    }
    if (!loaded) return;
    let stale = false;
    const timer = setTimeout(() => {
      loaded.find(query).then(
        (all) => {
          if (stale) return;
          const found = limit ? within(all, limit) : all;
          const at = view.current?.state.selection.main.from ?? 0;
          show(found, found.starts.length ? nearest(found.starts, at) : -1);
        },
        (error) => {
          if (stale) return;
          clear(
            error instanceof TooSlow
              ? {
                  short: t('Chạy quá lâu'),
                  why: t('Biểu thức này chạy quá lâu nên đã bị dừng'),
                }
              : { short: t('Biểu thức sai'), why: t('Biểu thức chính quy viết sai') },
          );
        },
      );
    }, TYPING);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [loaded, query, limit, show, mark, view]);

  const step = useCallback(
    (way: 1 | -1) => {
      const { found, current: index } = current.current;
      const count = found?.starts.length;
      remember();
      if (found && count) show(found, (index + way + count) % count);
    },
    [show],
  );

  const selectAll = () => {
    const now = view.current;
    const { found, current: index } = state;
    if (!now || !found?.starts.length) return;
    const ranges = Array.from(found.starts.slice(0, MOST), (from, at) =>
      EditorSelection.range(from, found.ends[at] ?? from),
    );
    const main = Math.min(Math.max(index, 0), ranges.length - 1);
    now.dispatch({ selection: EditorSelection.create(ranges, main) });
    now.focus();
  };

  const toggleZone = () => {
    if (limit) {
      narrow(null);
      return true;
    }
    const selected = view.current?.state.selection.main;
    // Chỗ đang đứng cũng đang được bôi đen, nhưng không phải vùng người dùng chọn.
    const isHit = selected && state.found?.starts[state.current] === selected.from;
    if (!selected || selected.empty || isHit) return false;
    narrow({ from: selected.from, to: selected.to });
    return true;
  };

  return {
    count: state.found?.starts.length ?? 0,
    more: state.found?.more ?? false,
    current: state.current,
    problem: state.problem,
    zoned: limit !== null,
    // Câu tìm đổi thì hiệu ứng phía trên tự tìm lại.
    seek: () => {},
    step,
    selectAll,
    toggleZone,
    close: () => {
      remember();
      onClose();
    },
  };
}

/** Những kết quả nằm trọn trong một đoạn. */
function within({ starts, ends, more }: Found, { from, to }: Zone): Found {
  const inside = (_: number, at: number) => (starts[at] ?? 0) >= from && (ends[at] ?? 0) <= to;
  return { starts: starts.filter(inside), ends: ends.filter(inside), more };
}
