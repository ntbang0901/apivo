import { t } from '@/i18n';
import { forgetDoc } from '@/state/docs';
import { hasUnsaved, shownName } from '@/state/drafts';
import { itemOf, openOf } from '@/state/examples';
import { useSettings } from '@/state/settings';
import { isElsewhere, removeTab, reopenClosedTab, type TabData } from '@/state/tabs';
import { nameOf } from '@/state/tree';
import { undoable } from '@/state/undo';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { putBack, snapshot } from './reopen';
import { save } from './saving';
import { kindOf, tabName } from './tabNames';

/**
 * The items that lose unsaved text when these tabs close. If another tab still edits the same item the text
 * survives.
 */
function endangered(tabs: TabData[]): TabData[] {
  const found = new Map<string, TabData>();
  for (const tab of tabs) {
    const open = openOf(tab);
    if (open && hasUnsaved(open) && !isElsewhere(tab, tabs)) found.set(open.id, tab);
  }
  return [...found.values()];
}

const nameIn = (tab: TabData): string => {
  const open = openOf(tab);
  return open ? nameOf({ id: open.id, name: shownName(open) }) : '';
};

/**
 * Closes tabs, asking first if there are unsaved changes. `false` when the user changes their mind. Without
 * asking the changes are kept and show when reopened.
 */
export async function closeTabs(
  tabs: TabData[],
  asks = useSettings.getState().confirmClose,
): Promise<boolean> {
  for (const kind of new Set(tabs.map(kindOf))) {
    const own = tabs.filter((tab) => kindOf(tab) === kind);
    if (kind?.leave && !(await kind.leave(own))) return false;
  }
  const unsaved = endangered(tabs);
  let answer: Answer | undefined;
  if (unsaved.length && asks) {
    const names = unsaved.map(nameIn);
    answer = await openDialog<Answer>((close) => <Unsaved names={names} close={close} />);
    if (!answer) return false;
    if (answer === 'save') {
      for (const tab of unsaved) if (!(await save(itemOf(tab) ?? ''))) return false;
    }
  }
  const keeps = !asks;
  // Discarding changes loses text, so it must be recoverable.
  if (answer === 'discard') offerUndo(tabs);
  for (const tab of tabs) removeTab(tab, keeps);
  if (keeps && unsaved.length) {
    toast(t('Kept the unsaved changes of {count} {count:tab|tabs}', { count: unsaved.length }), {
      description: t('Reopen the tab to continue.'),
      action: {
        label: t('Reopen'),
        run: () => unsaved.forEach((tab) => void reopenClosedTab(tab)),
      },
    });
  }
  return true;
}

/** Call before closing: reports once, with a button putting everything back. */
function offerUndo(tabs: TabData[]): void {
  const closing = snapshot(tabs);
  const [only] = tabs;
  const title =
    tabs.length === 1 && only
      ? t('Closed {name}', { name: nameIn(only) || tabName(only) })
      : t('Discarded {count} {count:tab|tabs}', { count: tabs.length });
  undoable(title, () => putBack(closing));
}

/**
 * Discards half-edited tabs without asking: a saved item loses its changes, a draft loses everything. Undo
 * brings it back.
 */
export function discardTabs(tabs: TabData[]): void {
  offerUndo(tabs);
  for (const tab of tabs) {
    const open = openOf(tab);
    const isShared = isElsewhere(tab, tabs);
    removeTab(tab);
    if (!open || isShared) continue;
    forgetDoc(open.id);
  }
}

type Answer = 'save' | 'discard';

function Unsaved({ names, close }: { names: string[]; close: (answer?: Answer) => void }) {
  const [first = ''] = names;
  const one = names.length === 1;
  return (
    <Dialog
      title={one ? t('Save “{name}” before closing?', { name: first }) : t('Save before closing?')}
      description={
        one
          ? t("If you don't save, your latest changes will be lost.")
          : t(
              "{count} {count:tab has|tabs have} unsaved changes. If you don't save, they will be lost.",
              {
                count: names.length,
              },
            )
      }
      submitLabel={one ? t('Save') : t('Save all')}
      extra={<Button onClick={() => close('discard')}>{t("Don't save")}</Button>}
      onClose={() => close()}
      onSubmit={() => close('save')}
    >
      {!one && (
        <ul>
          {names.map((name, index) => (
            <li key={`${index} ${name}`}>{name}</li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}
