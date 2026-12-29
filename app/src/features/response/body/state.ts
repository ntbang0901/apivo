import { type RefObject, useEffect, useRef } from 'react';
import { create } from 'zustand';
import type { ContentKind } from '@/engine/api';
import { keepApart } from '@/state/apart';
import { useMemory } from '@/state/memory';
import type { FilterLanguage } from './filter/suggest';
import type { Mode } from './kinds';

/** Cách xem người dùng đã chọn cho một request. Thiếu mục nào thì app tự quyết mục đó. */
export interface Look {
  mode?: Mode;
  kind?: ContentKind;
  charset?: string;
}

const AUTO: Look = {};

export const lookKey = (id: string): string => `response look ${id}`;
export const useLook = (id: string) => useMemory(lookKey(id), AUTO);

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

type Tool = 'findOpen' | 'filterOpen';

export interface Tools {
  findOpen: boolean;
  filterOpen: boolean;
  draft: string;
  /** Người dùng chọn ngôn ngữ thay cho app. */
  language: FilterLanguage | null;
  filter: Expression | null;
  /** Ô người dùng vừa gọi và chưa nhận con trỏ. */
  called: Tool | null;
  /** JSON hay SVG này xem trước được không. Chưa đọc xong body thì là `null`. */
  hasPreview: boolean | null;
  /** Names of long bodies the user still wants colored. */
  colored: string | null;
}

const NOTHING: Tools = {
  findOpen: false,
  filterOpen: false,
  draft: '',
  language: null,
  filter: null,
  called: null,
  hasPreview: null,
  colored: null,
};

/** Ô tìm và ô lọc của từng request. Gửi lại thì cả hai còn nguyên. */
const useAll = create<Record<string, Tools>>(() => ({}));
keepApart(useAll.getState, (all) => useAll.setState(all, true));

export const toolsOf = (id: string): Tools => useAll.getState()[id] ?? NOTHING;
export const useTools = (id: string): Tools => useAll((all) => all[id] ?? NOTHING);

export function changeTools(id: string, change: Partial<Tools>): void {
  useAll.setState((all) => ({ [id]: { ...(all[id] ?? NOTHING), ...change } }));
}

export const openTool = (id: string, tool: Tool): void =>
  changeTools(id, { [tool]: true, called: tool });

/**
 * Ô vừa được gọi nhận con trỏ đúng một lần. Response mới về dựng lại cả khung, lúc đó con trỏ phải ở
 * yên chỗ người dùng đang gõ.
 */
export function useCalled(id: string, tool: Tool): RefObject<HTMLInputElement | null> {
  const input = useRef<HTMLInputElement>(null);
  const isCalled = useTools(id).called === tool;
  useEffect(() => {
    if (!isCalled || !input.current) return;
    input.current.focus();
    input.current.select();
    changeTools(id, { called: null });
  }, [id, isCalled]);
  return input;
}

interface Controls {
  pane: HTMLElement;
  /** Body đang hiện bằng chữ nên tìm được. */
  canFind: boolean;
  canFilter: boolean;
}

/** Khung body đang hiện của từng request, để phím tắt biết mình làm được gì. */
export const shownBodies = new Map<string, Controls>();
