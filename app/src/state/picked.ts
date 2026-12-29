import { nodeOf } from './tree';

let picked: string[] = [];

/** The tree reports the selected rows, so commands of other features act on exactly those. */
export function setPicked(keys: string[]): void {
  picked = keys;
}

/** The items selected in the tree, without drafts and examples. */
export const pickedItems = (): string[] => picked.filter((id) => nodeOf(id));

/** The user is working in the tree, not in the editor. */
export const isInTree = (): boolean => Boolean(document.activeElement?.closest('[role="tree"]'));
