import { t } from '@/i18n';
import { exampleOf } from '@/state/examples';
import type { TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';

/** The example's name, for the tab list and command palette. */
export function exampleName({ id }: TabData): string {
  const known =
    exampleOf(id)?.example ??
    Object.values(useTree.getState().nodes)
      .flatMap(({ examples }) => examples)
      .find((one) => one.id === id);
  return known?.name ?? t('Example');
}
