import { create } from 'zustand';
import type { HistoryEntry, HistoryFilter, HistoryOutcome } from '@/engine/api';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { nameOf, nodeOf } from '@/state/tree';
import { EVERYTHING, openFeed } from './feeds';

export interface Filter {
  text: string;
  method: string | null;
  outcome: HistoryOutcome | null;
  kept: boolean;
  /** ID của collection. */
  within: string | null;
}

export const NO_FILTER: Filter = {
  text: '',
  method: null,
  outcome: null,
  kept: false,
  within: null,
};

/** Bộ lọc và những dòng đang chọn của mục Lịch sử trong thanh bên. */
export const useHistoryView = create<{
  filter: Filter;
  selected: ReadonlySet<number>;
  /** Dòng mà phím mũi tên đi từ đó. */
  cursor: number | null;
  /** Đầu cố định khi chọn một dải bằng Shift. */
  anchor: number | null;
}>(() => ({ filter: NO_FILTER, selected: new Set(), cursor: null, anchor: null }));

export const isFiltering = ({ text, method, outcome, kept, within }: Filter): boolean =>
  Boolean(text.trim() || method || outcome || kept || within);

function paramsOf({ text, method, outcome, kept, within }: Filter): HistoryFilter {
  return {
    ...(text.trim() ? { text } : {}),
    ...(method ? { method } : {}),
    ...(outcome ? { outcome } : {}),
    ...(kept ? { kept } : {}),
    ...(within ? { within } : {}),
  };
}

/** Gõ nhanh thì chỉ tìm một lần. */
const TYPING_DELAY = 120;
let typing: ReturnType<typeof setTimeout> | undefined;

export function showHistory(): void {
  clearTimeout(typing);
  void openFeed(EVERYTHING, paramsOf(useHistoryView.getState().filter));
}

export function changeFilter(change: Partial<Filter>): void {
  useHistoryView.setState(({ filter }) => ({ filter: { ...filter, ...change } }));
  clearTimeout(typing);
  if (change.text) typing = setTimeout(showHistory, TYPING_DELAY);
  else showHistory();
}

let isAskedToFocus = false;

/** Mở bằng phím tắt thì con trỏ phải vào ô tìm, không thì còn phải bấm Tab nhiều lần mới tới. */
export function askForFocus(): void {
  isAskedToFocus = true;
}

export function takeFocus(): boolean {
  const asked = isAskedToFocus;
  isAskedToFocus = false;
  return asked;
}

export const clearFilter = (): void => changeFilter(NO_FILTER);

export function outcomeName(outcome: HistoryOutcome): string {
  return {
    success: t('Thành công'),
    clientError: t('Lỗi 4xx'),
    serverError: t('Lỗi 5xx'),
    noResponse: t('Không nhận được response'),
  }[outcome];
}

function placeName(id: string): string {
  const node = nodeOf(id);
  return node ? nameOf(node) : t('Collection đã xóa');
}

/** Bộ lọc viết thành chữ, để không quên là danh sách đang bị lọc. Chữ đang tìm đã thấy ở ô tìm. */
export function filterWords({ method, outcome, kept, within }: Filter): string[] {
  return [
    method,
    outcome && outcomeName(outcome),
    kept && t('Đã ghim'),
    within && placeName(within),
  ].filter((word) => typeof word === 'string');
}

export function select(ids: number[], cursor = ids.at(-1) ?? null): void {
  useHistoryView.setState({ selected: new Set(ids), cursor, anchor: cursor });
}

export function toggle(id: number): void {
  useHistoryView.setState(({ selected }) => {
    const next = new Set(selected);
    if (!next.delete(id)) next.add(id);
    return { selected: next, cursor: id, anchor: id };
  });
}

/** Chọn từ đầu cố định tới dòng này. */
export function extendTo(id: number, entries: HistoryEntry[]): void {
  const { anchor } = useHistoryView.getState();
  const at = (one: number | null) => entries.findIndex((entry) => entry.id === one);
  const [from, to] = [at(anchor), at(id)];
  if (from < 0 || to < 0) {
    select([id]);
    return;
  }
  const range = entries.slice(Math.min(from, to), Math.max(from, to) + 1);
  useHistoryView.setState({ selected: new Set(range.map((entry) => entry.id)), cursor: id });
}

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useHistoryView.setState({ filter: NO_FILTER, selected: new Set(), cursor: null, anchor: null });
});
