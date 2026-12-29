import { type RefObject, useEffect, useRef } from 'react';
import { create } from 'zustand';
import type { ContentKind } from '@/engine/api';
import { keepApart } from '@/state/apart';
import { useMemory } from '@/state/memory';
import type { FilterLanguage } from './filter/suggest';
import type { Mode } from './kinds';

/** The view the user chose for a request. Anything missing the app decides. */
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

/** Expressions recently used for this request, newest first. */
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
  /** The user chose the language over the app. */
  language: FilterLanguage | null;
  filter: Expression | null;
  /** The box the user just called, not yet focused. */
  called: Tool | null;
  /** Whether this JSON or SVG can be previewed. `null` until the body is read. */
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

/** The find and filter boxes of each request. Both survive sending again. */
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
 * The box just called is focused exactly once. A new response rebuilds the pane, and focus must stay where
 * the user is typing.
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
  /** The body is shown as text, so it can be searched. */
  canFind: boolean;
  canFilter: boolean;
}

/** The body pane shown per request, so shortcuts know what they can do. */
export const shownBodies = new Map<string, Controls>();
