import { create } from 'zustand';
import type { ContentKind } from '@/engine/api';
import { useMemory } from '@/state/memory';
import type { FilterLanguage } from './filter/suggest';
import type { Mode } from './kinds';
import type { Query } from './text/find';

/** Cách xem người dùng đã chọn cho một request. Thiếu mục nào thì app tự quyết mục đó. */
export interface Look {
  mode?: Mode;
  kind?: ContentKind;
  charset?: string;
}

const AUTO: Look = {};

export const useLook = (id: string) => useMemory(`response look ${id}`, AUTO);

export interface Expression {
  language: FilterLanguage;
  text: string;
}

const RECENT = 10;
const NONE: Expression[] = [];

/** Các biểu thức vừa dùng cho request này, mới đứng trước. */
export function useRecentFilters(id: string): [Expression[], (used: Expression) => void] {
  const [list, setList] = useMemory(`response filters ${id}`, NONE);
  const add = (used: Expression) =>
    setList((old) => [used, ...old.filter(({ text }) => text !== used.text)].slice(0, RECENT));
  return [list, add];
}

interface Tools {
  findOpen: boolean;
  query: Query;
  filterOpen: boolean;
  draft: string;
  /** Người dùng chọn ngôn ngữ thay cho app. */
  language: FilterLanguage | null;
  filter: Expression | null;
  /** Tăng lên mỗi lần người dùng gọi ô tìm hay ô lọc, để ô đó nhận con trỏ. */
  calls: number;
}

const NOTHING: Tools = {
  findOpen: false,
  query: { text: '', matchCase: false, wholeWord: false, regexp: false },
  filterOpen: false,
  draft: '',
  language: null,
  filter: null,
  calls: 0,
};

/** Ô tìm và ô lọc của từng request. Gửi lại thì cả hai còn nguyên. */
const useAll = create<Record<string, Tools>>(() => ({}));

export const useTools = (id: string): Tools => useAll((all) => all[id] ?? NOTHING);

export function changeTools(id: string, change: Partial<Tools>): void {
  useAll.setState((all) => ({ [id]: { ...(all[id] ?? NOTHING), ...change } }));
}

export function openTool(id: string, tool: 'findOpen' | 'filterOpen'): void {
  const { calls } = useAll.getState()[id] ?? NOTHING;
  changeTools(id, { [tool]: true, calls: calls + 1 });
}

interface Controls {
  pane: HTMLElement;
  /** Body đang hiện bằng chữ nên tìm được. */
  canFind: boolean;
  canFilter: boolean;
}

/** Khung body đang hiện của từng request, để phím tắt biết mình làm được gì. */
export const shownBodies = new Map<string, Controls>();
