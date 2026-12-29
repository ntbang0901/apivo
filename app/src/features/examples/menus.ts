import { BookmarkPlus, Flag, FlagOff, FlaskConical } from 'lucide-react';
import type { SendReport, TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import type { ExampleMenuPlace } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { examplesIn } from '@/state/examples';
import { nodeOf } from '@/state/tree';
import type { MenuEntry } from '@/ui/Menu';
import { setBaseline } from '../parts/examples';
import { saveAsExample } from './save';
import { shownExample } from './show';
import { createExample, tryExample } from './work';

/** The menu of a request in the tree. */
export function requestEntries(nodes: TreeNode[]): MenuEntry[] {
  const [node] = nodes;
  if (nodes.length !== 1 || node?.kind !== 'request') return [];
  return [
    {
      label: t('Add an empty example'),
      icon: BookmarkPlus,
      onSelect: () => void createExample(node.id),
    },
  ];
}

/** The menu of the response pane. */
export function responseEntries(id: string, { response }: SendReport): MenuEntry[] {
  if (!response || shownExample(id)) return [];
  return [
    {
      label: t('Save as example'),
      icon: BookmarkPlus,
      onSelect: () => void saveAsExample(id),
    },
  ];
}

/** The menu of an example, in the tree and in its tab. */
export function exampleEntries(
  request: string,
  ids: string[],
  { hasTryButton = false }: ExampleMenuPlace = {},
): MenuEntry[] {
  const [id] = ids;
  if (ids.length !== 1 || !id) return [];
  const known = [...examplesIn(docOf(request)), ...(nodeOf(request)?.examples ?? [])];
  const isBaseline = known.find((one) => one.id === id)?.baseline ?? false;
  return [
    !hasTryButton && {
      label: t('Try it'),
      icon: FlaskConical,
      onSelect: () => void tryExample(request, id),
    },
    {
      label: isBaseline ? t('Remove baseline') : t('Set as baseline'),
      icon: isBaseline ? FlagOff : Flag,
      onSelect: () => void setBaseline(request, id, !isBaseline),
    },
  ];
}
