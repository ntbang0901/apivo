import { create } from 'zustand';
import type { Doc } from '@/engine/api';
import { valueText } from './localValues';

/** A stretch of text in a tree item. */
export interface TextSpot {
  /** The field's JSON pointer, for example `/headers/0/value` or `/scripts/afterResponse`. */
  pointer: string;
  from: number;
  to: number;
}

export interface Target extends TextSpot {
  id: string;
  /** `false` while the user is still walking a list, where focus must stay. */
  focus: boolean;
  /** Different on every call, so clicking the same place again still works. */
  at: number;
}

/** The wanted field may not be shown yet, but beyond this the user has moved on. */
const PATIENCE = 4_000;

export const useTarget = create<{ target: Target | null }>(() => ({ target: null }));

/** Takes the user to the exact stretch. The input holding it takes it when showing or just shown. */
export function reveal(target: Omit<Target, 'at'>): void {
  useTarget.setState({ target: { ...target, at: performance.now() } });
}

/** The text at a JSON pointer of the document. */
export function textAt(doc: Doc, pointer: string): string {
  let value: unknown = doc;
  for (const part of pointer.split('/').slice(1)) {
    const key = part.replaceAll('~1', '/').replaceAll('~0', '~');
    value = (value as Record<string, unknown> | undefined)?.[key];
  }
  return valueText((value ?? null) as Parameters<typeof valueText>[0]);
}

/**
 * Like `reveal`, for a position counted in `doc`'s text. Inputs count a Windows line ending as one character,
 * the file as two.
 */
export function revealIn(doc: Doc, target: Omit<Target, 'at'>): void {
  const text = textAt(doc, target.pointer);
  const shown = (at: number) => at - (text.slice(0, at).match(/\r\n/g)?.length ?? 0);
  reveal({ ...target, from: shown(target.from), to: shown(target.to) });
}

export const isFresh = ({ at }: Target): boolean => performance.now() - at < PATIENCE;

export function reached(target: Target): void {
  if (useTarget.getState().target === target) useTarget.setState({ target: null });
}
