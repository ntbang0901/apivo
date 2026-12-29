import { useEffect, useState } from 'react';
import { CompareView, type Side } from '@/editor/CompareView';
import type { Compared, Doc, Reconciled } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { blockedSave, docOf, editDoc, saveDoc, settleDoc } from '@/state/docs';
import { mayWrite } from '@/state/saveGuards';
import { openItem } from '@/state/tabs';
import { isItem, nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import styles from './conflict.module.css';
import { partName } from './partNames';

type Answer = 'mine' | 'theirs' | 'both';

/**
 * The file and the edited version differ in the same place: show both and let the user choose. Returns
 * `false` when they close the dialog without choosing, or moved to another workspace.
 */
export async function settleConflict(id: string): Promise<boolean> {
  const workspace = currentWorkspace();
  let found = await readBoth(id);
  let answer: Answer | undefined = 'mine';
  // Meanwhile the file may have been fixed so there is no clash any more.
  while (found?.conflicts.length) {
    const shown: Reconciled = found;
    answer = await openDialog<Answer>((close) => <Conflict id={id} found={shown} close={close} />);
    if (!answer || workspace !== currentWorkspace()) return false;
    // The dialog may stay open any length of time, so the chosen version may no longer be the file's.
    found = await readBoth(id);
    if (found?.revision === shown.revision) break;
    toast(t('The file was changed again. Take another look at both versions.'));
    answer = 'mine';
  }
  if (!found || workspace !== currentWorkspace()) return false;
  const saved = { doc: found.theirs, revision: found.revision };
  const { doc: mine } = found;
  if (answer === 'mine') {
    settleDoc(id, mine, saved);
    const result = await saveDoc(id);
    if (result === 'blocked') toast(blockedSave(), { kind: 'warn' });
    return result === 'saved';
  }
  if (answer === 'both' && !(await saveBeside(id, mine))) return false;
  settleDoc(id, found.theirs, saved);
  if (answer === 'theirs') {
    toast(t("Switched to the file's version"), {
      kind: 'ok',
      action: { label: t('Undo'), run: () => editDoc(id, mine) },
    });
  }
  return true;
}

/** The edited version, the file's version right now, and where the two clash. */
async function readBoth(id: string): Promise<Reconciled | null> {
  const open = docOf(id);
  if (!open?.saved) return null;
  return call('item.reconcile', { id, base: open.saved.doc, mine: open.doc });
}

export function openConflict(id: string): void {
  settleConflict(id).catch((error) => toastError(t("Couldn't save"), error));
}

/**
 * The user's version becomes its own item right after the original. `false` when it was not written to file.
 */
async function saveBeside(id: string, mine: Doc): Promise<boolean> {
  const parent = nodeOf(id)?.parent;
  const place = parent ? { parent, index: (nodeOf(parent)?.children.indexOf(id) ?? 0) + 1 } : {};
  const doc: Doc = { ...mine, name: t('{name} (mine)', { name: mine.name }).trim() };
  if (!(await mayWrite(id, doc))) {
    toast(blockedSave(), { kind: 'warn' });
    return false;
  }
  const created = await call('item.create', { doc, place });
  openItem(created.id);
  return true;
}

interface Props {
  id: string;
  found: Reconciled;
  close: (answer?: Answer) => void;
}

function Conflict({ id, found: { doc, theirs, conflicts }, close }: Props) {
  const [reveal, setReveal] = useState(false);
  const [sides, setSides] = useState<{ mine: Side; theirs: Side; hidden: boolean } | null>(null);
  useEffect(() => {
    let stale = false;
    const show = ({ mine, theirs, hidden }: Compared) => {
      if (stale) return;
      setSides({
        mine: { title: t('Mine'), text: mine },
        theirs: { title: t('In the file'), text: theirs },
        hidden,
      });
    };
    call('item.compare', { mine: doc, theirs, reveal })
      .then(show)
      .catch((error) => toastError(t("Couldn't compare the versions"), error));
    return () => {
      stale = true;
    };
  }, [doc, theirs, reveal]);
  return (
    <Dialog
      title={t('“{name}” was just changed outside the app', {
        name: nameOf({ id, name: doc.name }),
      })}
      description={t(
        'Changed on both sides: {parts}. Everything else is already merged into your version. The version you choose ends up in the file.',
        { parts: conflicts.map(partName).join(', ') },
      )}
      size="full"
      submitLabel={t('Keep mine')}
      extra={
        <>
          <Button onClick={() => close('theirs')}>{t("Use the file's version")}</Button>
          {isItem(doc.kind) && (
            <Button onClick={() => close('both')}>
              {doc.kind === 'request'
                ? t('Save mine as a new request')
                : t('Save mine as a new item')}
            </Button>
          )}
        </>
      }
      onClose={() => close()}
      // A file that became another kind cannot be overwritten; only take it or keep both.
      onSubmit={doc.kind === theirs.kind ? () => close('mine') : undefined}
    >
      <div className={styles.compare}>
        {sides && <CompareView left={sides.mine} right={sides.theirs} />}
      </div>
      {sides?.hidden && (
        <Checkbox label={t('Show secret values too')} checked={reveal} onChange={setReveal} />
      )}
    </Dialog>
  );
}
