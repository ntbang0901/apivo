import type { Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt, describeItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { useSession, workspaceTitle } from '@/state/session';
import { isGroup, isItem, nodeOf, outermost, useTree } from '@/state/tree';
import { copyInto, linkInto, move } from './actions';
import { askBeforePaste, mustAsk } from './transfer/PasteDialog';
import { transfer } from './transfer/run';
import { revealItem } from './view';

interface Clipboard {
  ids: string[];
  /** Name of the first item, since another workspace can no longer look it up. */
  name: string;
  isCut: boolean;
  /** It is a collection, so it can only be pasted at the top level. */
  areRoots: boolean;
  /** The workspace holding them. Still pasteable after another workspace is opened. */
  workspace: { id: string; path: string } | null;
}

let clipboard: Clipboard | null = null;

export function copyItems(ids: string[], isCut = false): void {
  if (!ids.length) return;
  const areRoots = ids.some((id) => nodeOf(id)?.kind === 'collection');
  const { workspace } = useSession.getState();
  const items = outermost(ids);
  clipboard = { ids: items, name: describeItems(items).name, isCut, areRoots, workspace };
}

const isFromHere = ({ workspace }: Clipboard) =>
  workspace?.id === useSession.getState().workspace?.id;

/** What can still be pasted: things deleted from this workspace are dropped. */
function contents(): Clipboard | null {
  if (!clipboard || !isFromHere(clipboard)) return clipboard;
  const ids = clipboard.ids.filter((id) => nodeOf(id));
  return ids.length ? { ...clipboard, ids } : null;
}

/** An empty `target` is the top level of the tree. */
export function canPaste(target: string | null): boolean {
  const found = contents();
  if (!found) return false;
  return found.areRoots ? !target || nodeOf(target)?.kind === 'collection' : target !== null;
}

/** Only HTTP requests have linked copies, and only within one workspace. */
export function canPasteLinked(target: string): boolean {
  if (!clipboard || !isFromHere(clipboard) || !canPaste(target)) return false;
  return clipboard.ids.some((id) => {
    const kind = nodeOf(id)?.kind;
    return kind === 'request' || isGroup(kind);
  });
}

/** Into the selected folder, or right below the selected request. */
function placeFor(target: string | null, areRoots: boolean): Spot {
  if (!target) return {};
  const node = nodeOf(target);
  if (areRoots) return { index: useTree.getState().collections.indexOf(target) + 1 };
  if (!node || !isItem(node.kind) || !node.parent) return { parent: target };
  const siblings = nodeOf(node.parent)?.children ?? [];
  return { parent: node.parent, index: siblings.indexOf(target) + 1 };
}

/** Pastes as copies that follow the original: when it changes, they change. */
export async function pasteLinked(target: string): Promise<void> {
  const found = contents();
  if (found && canPasteLinked(target)) await linkInto(found.ids, placeFor(target, found.areRoots));
}

export async function paste(target: string | null): Promise<void> {
  const found = contents();
  if (!found || !canPaste(target)) return;
  const place = placeFor(target, found.areRoots);
  if (!isFromHere(found)) return pasteFromElsewhere(found, place);
  if (!found.isCut) return copyInto(found.ids, place);
  clipboard = null;
  await move(found.ids, place);
}

async function pasteFromElsewhere(found: Clipboard, place: Spot): Promise<void> {
  const { ids, name, isCut, workspace } = found;
  if (!workspace) return;
  const from = workspace.path;
  const needs = await attempt(t("Couldn't paste"), () => call('item.needs', { ids, from }));
  if (!needs) return;
  const environments = mustAsk(needs) ? await askBeforePaste(needs) : [];
  if (!environments) return;
  const here = workspaceTitle(useSession.getState().workspace);
  const pasted = await transfer({ ids, name, from, place, environments, isMove: isCut }, here);
  if (!pasted) return;
  if (isCut) clipboard = null;
  for (const id of pasted) revealItem(id);
}
