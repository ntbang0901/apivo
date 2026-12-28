import { closeSearchPanel, getSearchQuery, SearchQuery, setSearchQuery } from '@codemirror/search';
import { EditorSelection, type StateEffect } from '@codemirror/state';
import { EditorView, type ViewUpdate } from '@codemirror/view';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { t } from '@/i18n';
import type { FindHost } from './extension';
import type { Finder } from './FindBox';
import { remember, useKept } from './kept';
import { type Hit, hits, MOST, roleAt, swapFor } from './matches';
import { ruler } from './ruler';
import { setZone, zone } from './zone';

const AFTER_TYPING = 150;

/** Những việc của ô tìm trên khung soạn nó đang mở. `json` thì tìm riêng được tên trường, giá trị. */
export function useFind({ view, subscribe }: FindHost, json: boolean, readOnly: boolean): Finder {
  const [version, setVersion] = useState(0);
  const [replaced, setReplaced] = useState<number | null>(null);
  /** Chỗ bắt đầu tìm, để gõ thêm chữ không nhảy lần lượt xuống cuối. */
  const start = useRef(view.state.selection.main.from);
  const mine = useRef(false);
  const asJson = useRef(json);
  asJson.current = json;

  const query = useCallback(() => {
    const kept = useKept.getState();
    return new SearchQuery({
      search: kept.search,
      replace: kept.replace,
      caseSensitive: kept.caseSensitive,
      wholeWord: kept.wholeWord,
      regexp: kept.regexp,
      literal: !kept.regexp,
      test: (_, state, from, to) => {
        const limit = state.field(zone);
        if (limit && (from < limit.from || to > limit.to)) return false;
        const role = asJson.current ? useKept.getState().role : 'all';
        return role === 'all' || roleAt(state.doc, from, to) === role;
      },
    });
  }, []);
  const send = useCallback(
    (more: StateEffect<unknown>[] = []) => {
      mine.current = true;
      view.dispatch({ effects: [...more, setSearchQuery.of(query())] });
      mine.current = false;
    },
    [view, query],
  );
  const go = useCallback(
    (hit: Hit) => {
      start.current = hit.from;
      const range = EditorSelection.range(hit.from, hit.to);
      view.dispatch({
        selection: { anchor: hit.from, head: hit.to },
        effects: EditorView.scrollIntoView(range, { y: 'nearest', yMargin: 72 }),
        userEvent: 'select.search',
      });
    },
    [view],
  );

  /** Gõ tới đâu nhảy tới chỗ khớp gần nhất tính từ nơi bắt đầu tìm tới đó. */
  const seek = () => {
    setReplaced(null);
    send();
    const list = hits(view.state, getSearchQuery(view.state));
    const near = list.find((hit) => hit.from >= start.current) ?? list[0];
    if (!near) return;
    const from = start.current;
    go(near);
    start.current = from;
  };

  const step = (way: 1 | -1) => {
    remember();
    const list = hits(view.state, getSearchQuery(view.state));
    const { from, to } = view.state.selection.main;
    const next =
      way > 0
        ? (list.find((hit) => hit.from >= to && hit.from > from) ?? list[0])
        : (list.findLast((hit) => hit.to <= from) ?? list.at(-1));
    if (next) go(next);
  };

  // Đếm lại chỉ khi khung báo đổi, không phải mỗi lần ô tìm vẽ lại.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi là chữ hay câu tìm đã đổi
  const list = useMemo(() => hits(view.state, getSearchQuery(view.state)), [view, version]);
  const { from, to } = view.state.selection.main;
  const current = list.findIndex((hit) => hit.from === from && hit.to === to);

  const swap = (hit: Hit) => ({
    from: hit.from,
    to: hit.to,
    insert: swapFor(view.state, hit, getSearchQuery(view.state), useKept.getState().keepCase),
  });
  const replaceOne = () => {
    const hit = list[current];
    if (!hit) return step(1);
    const change = swap(hit);
    view.dispatch({
      changes: change,
      selection: { anchor: hit.from + change.insert.length },
      userEvent: 'input.replace',
    });
    step(1);
  };
  const replaceAll = () => {
    const every = hits(view.state, getSearchQuery(view.state), Number.POSITIVE_INFINITY);
    if (!every.length) return;
    remember();
    view.dispatch({ changes: every.map(swap), userEvent: 'input.replace.all' });
    setReplaced(every.length);
  };
  const selectAll = () => {
    if (!list.length) return;
    const ranges = list.map((hit) => EditorSelection.range(hit.from, hit.to));
    view.dispatch({
      selection: EditorSelection.create(ranges, Math.max(current, 0)),
      userEvent: 'select.search',
    });
    view.focus();
  };
  /** `false` khi chưa bôi đen đoạn nào để giới hạn. */
  const toggleZone = (): boolean => {
    const selected = view.state.selection.main;
    if (view.state.field(zone)) send([setZone.of(null)]);
    else if (selected.empty || current >= 0) return false;
    else {
      send([setZone.of({ from: selected.from, to: selected.to })]);
      start.current = selected.from;
      seek();
    }
    setVersion((version) => version + 1);
    return true;
  };
  const close = () => {
    remember();
    closeSearchPanel(view);
    view.focus();
  };

  /** Bôi đen vài chữ rồi mở thì tìm chữ đó, bôi đen nhiều dòng thì tìm trong mấy dòng đó. */
  const take = useCallback(() => {
    const selected = view.state.selection.main;
    const { doc } = view.state;
    const wide = doc.lineAt(selected.from).number !== doc.lineAt(selected.to).number;
    const text = view.state.sliceDoc(selected.from, selected.to);
    start.current = selected.from;
    if (text && !wide && text.length <= 200 && text !== useKept.getState().search) {
      useKept.setState({ search: text, regexp: false });
    }
    send(wide ? [setZone.of({ from: selected.from, to: selected.to })] : []);
  }, [view, send]);

  useEffect(() => {
    take();
    setVersion((version) => version + 1);
    let later = 0;
    const redraw = () => setVersion((version) => version + 1);
    const unsubscribe = subscribe((update: ViewUpdate) => {
      const asked = update.transactions.some((one) =>
        one.effects.some((effect) => effect.is(setSearchQuery)),
      );
      // Phím của CodeMirror đặt câu tìm riêng, không kèm vùng và phần đang lọc.
      if (asked && !mine.current) queueMicrotask(take);
      // Đang gõ vào chữ thì đợi ngừng tay mới đếm lại, để phím không khựng trên văn bản lớn.
      clearTimeout(later);
      if (update.docChanged) later = window.setTimeout(redraw, AFTER_TYPING);
      else if (asked || update.selectionSet) queueMicrotask(redraw);
    });
    return () => {
      clearTimeout(later);
      unsubscribe();
    };
  }, [subscribe, take]);

  useEffect(() => {
    const from = list.map((hit) => hit.from);
    const to = list.map((hit) => hit.to);
    view.plugin(ruler)?.show(from, to, current);
  }, [view, list, current]);

  const asked = getSearchQuery(view.state);

  return {
    count: list.length,
    more: list.length >= MOST,
    current,
    problem:
      asked.search && !asked.valid
        ? { short: t('Bad expression'), why: reason(asked.search) }
        : null,
    zoned: view.state.field(zone, false) != null,
    replaced,
    seek,
    step,
    selectAll,
    toggleZone,
    close,
    replace: readOnly ? undefined : { one: replaceOne, all: replaceAll, preview: () => send() },
  };
}

function reason(pattern: string): string {
  try {
    new RegExp(pattern, 'u');
    return '';
  } catch (error) {
    return error instanceof Error ? error.message.replace(/^Invalid regular expression: /, '') : '';
  }
}
