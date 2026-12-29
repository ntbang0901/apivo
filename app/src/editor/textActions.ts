import type { LucideIcon } from 'lucide-react';
import type { FocusedText } from './focused';

/**
 * Something that can be done with the text selected in an input, like storing it in a variable or the vault.
 */
export interface TextAction {
  id: string;
  order: number;
  title: () => string;
  icon: LucideIcon;
  run: (field: FocusedText) => unknown;
}

let actions: TextAction[] = [];

export function addTextActions(more: TextAction[]): void {
  actions = [...actions, ...more].toSorted((a, b) => a.order - b.order);
}

export const textActions = (): TextAction[] => actions;

/** Anything shorter is not yet a secret or a value worth naming. */
const SHORTEST = 4;
/** Waits until the user finishes selecting, so the button bar does not flicker with the cursor. */
export const SETTLE = 400;

/** A stretch already containing a variable cannot be stored whole in one place. */
export const isWorthy = (text: string): boolean =>
  text.trim().length >= SHORTEST && !/\{\{|\}\}/.test(text);

/**
 * Replaces the stretch `value` just stored with a reference to `name`. `false` when the script cannot take it
 * there, `undefined` when the field is read only or moved on to other content while the dialog was open.
 */
export const putBack = (field: FocusedText, value: string, name: string): boolean | undefined =>
  field.element.isConnected && field.selected() === value ? field.use?.(name) : undefined;
