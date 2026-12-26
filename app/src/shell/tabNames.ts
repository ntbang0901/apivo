import type { ComponentType } from 'react';
import { t } from '@/i18n';
import { docOf, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { allTabs, type TabData, useTabs } from '@/state/tabs';
import { isItem, nameOf, nodeOf, pathTo, useTree } from '@/state/tree';
import { kindLabel } from './kinds';
import { contributions } from './registry';

export const kindOf = ({ type }: TabData) =>
  contributions('tabs').find((kind) => kind.type === type);

/** Biểu tượng và tên như trên tab. */
export const labelOf = (tab: TabData): ComponentType<{ tab: TabData }> | undefined =>
  kindOf(tab)?.label;

/** Tên đầy đủ của tab, dùng để tìm và để đọc lên. */
export function tabName(tab: TabData): string {
  if (tab.type !== 'item') return kindOf(tab)?.name?.(tab) ?? tab.id;
  const open = docOf(tab.id);
  return nameOf({ id: tab.id, name: open ? shownName(open) : (nodeOf(tab.id)?.name ?? '') });
}

/** Các cấp chứa phần tử, từ ngoài vào. */
export function tabPlace(tab: TabData): string {
  const id = itemOf(tab);
  if (!id) return '';
  // Ví dụ nằm trong request nên tên request cũng là một cấp.
  const inside = pathTo(id).slice(0, tab.type === 'item' ? -1 : undefined);
  if (inside.length) return inside.map(({ name }) => name).join(' › ');
  return docOf(id)?.saved === null ? t('Chưa lưu vào collection nào') : '';
}

export function tabAddress({ type, id }: TabData): string {
  if (type !== 'item') return '';
  const doc = docOf(id)?.doc;
  if (doc?.kind === 'request') return `${doc.method} ${doc.url}`;
  if (doc && 'url' in doc) return `${kindLabel(doc.kind)} ${doc.url}`;
  const node = nodeOf(id);
  if (!node || !isItem(node.kind)) return '';
  const method = node.kind === 'request' ? (node.method ?? 'GET') : kindLabel(node.kind);
  return `${method} ${node.url ?? ''}`;
}

/** Tên folder chứa nó, chỉ khi có tab khác đang mang cùng tên. */
function twinPlace(tab: TabData): string {
  if (tab.type !== 'item') return '';
  const name = tabName(tab);
  const hasTwin = allTabs().some(
    (other) => other.type === 'item' && other.id !== tab.id && tabName(other) === name,
  );
  const [parent] = pathTo(tab.id).slice(-2, -1);
  return hasTwin ? (parent?.name ?? '') : '';
}

export function useTwinPlace(tab: TabData): string {
  const read = () => twinPlace(tab);
  useTabs(read);
  useTree(read);
  return useDocs(read);
}
