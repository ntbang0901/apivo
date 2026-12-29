import { create } from 'zustand';
import { createItem, duplicateItems, moveItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { blankEnvironment } from '@/state/blank';
import { openItem, openTab } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';

/** The row being renamed in the sidebar, and the environment menu in the title bar. */
export const useEnvironmentsView = create<{ renaming: string | null; picking: boolean }>(() => ({
  renaming: null,
  picking: false,
}));

/** After creating, opens it to fill in variables and lets the user name it in the sidebar. */
export async function addEnvironment(): Promise<void> {
  const doc = { kind: 'environment' as const, ...blankEnvironment(t('New environment')) };
  const id = await createItem(doc, {});
  if (!id) return;
  if (!activeEnvironment()) chooseEnvironment(id);
  showArea('sidebar', 'environments');
  openItem(id);
  useEnvironmentsView.setState({ renaming: id });
}

export async function duplicateEnvironment(id: string): Promise<void> {
  const [copy] = await duplicateItems([id]);
  if (!copy) return;
  openItem(copy);
  useEnvironmentsView.setState({ renaming: copy });
}

export const COMPARE = 'compare-environments';
export const openCompare = (): void => openTab({ type: COMPARE, id: COMPARE });

/** `step` is counted on the visible list: -1 is one row up. */
export async function shiftEnvironment(id: string, step: 1 | -1): Promise<void> {
  const { environments } = useTree.getState();
  const index = environments.indexOf(id);
  // The drop position is counted while the item is still in its old place, so going down has to pass the next
  // row entirely.
  await moveItems([id], { index: step < 0 ? index - 1 : index + 2 });
}
