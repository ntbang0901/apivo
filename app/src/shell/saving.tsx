import { useState } from 'react';
import type { Spot } from '@/engine/api';
import { t } from '@/i18n';
import { blockedSave, detachDoc, docOf, editDoc, forgetDoc, placeDoc, saveDoc } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { recall, remember } from '@/state/memory';
import { carry, showReport, useSends } from '@/state/send';
import { allTabs, replaceTab } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { openDialog } from '@/ui/dialogs';
import { TextArea, TextField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { settleConflict } from './conflict';
import { dropField, handOver, holdField } from './handover';
import { PlaceDialog } from './place/PlaceDialog';
import { itemKindOf } from './registry';
import styles from './saving.module.css';

/** The last save place, so it need not be chosen again. */
export const LAST_PLACE = 'last place';

/** Saves the open item. Returns its ID after saving, or `null` when not saved. */
export async function save(id: string): Promise<string | null> {
  try {
    const result = await saveDoc(id);
    if (result === 'saved') return id;
    if (result === 'unplaced') return await saveAs(id);
    if (result === 'left') return null;
    if (result === 'blocked') {
      toast(blockedSave(), { kind: 'warn' });
      return null;
    }
    return (await settleConflict(id)) ? id : null;
  } catch (error) {
    toastError(t("Couldn't save"), error);
    return null;
  }
}

/** Asks for name and place, then moves the tab to the saved version. */
export async function saveAs(id: string): Promise<string | null> {
  const open = docOf(id);
  if (!open || !isItem(open.doc.kind)) return null;
  const isRequest = open.doc.kind === 'request';
  const title = isRequest ? t('Save request') : t('Save item');
  const initial = {
    name: shownName(open),
    description: open.doc.description,
    parent: nodeOf(id)?.parent ?? open.parent ?? recall<string | null>(LAST_PLACE, null),
  };
  holdField(id);
  const answer = await openDialog<Place>((close) => (
    <SaveDialog title={title} initial={initial} close={close} />
  ));
  if (!answer) {
    dropField();
    return null;
  }
  try {
    if (answer.description !== open.doc.description) {
      editDoc<'request'>(id, { description: answer.description });
    }
    const placed = await placeAt(id, { parent: answer.parent }, answer.name);
    remember(LAST_PLACE, answer.parent);
    return placed;
  } catch (error) {
    dropField();
    toastError(t("Couldn't save"), error);
    return null;
  }
}

/** Puts an item into the tree. Its tab and viewed response, if any, follow to the saved version. */
export async function placeAt(id: string, place: Spot, name: string): Promise<string> {
  const kind = itemKindOf(docOf(id)?.doc.kind);
  const placed = await placeDoc(id, place, name);
  carryReport(id, placed);
  kind?.moved?.(id, placed);
  handOver(id, placed);
  const isMoved = replaceTab({ type: 'item', id }, { type: 'item', id: placed });
  const isShown = isMoved || allTabs().some((tab) => itemOf(tab) === placed);
  if (!isShown) forgetDoc(placed);
  return placed;
}

/** The request just got another ID, while the viewed response is still its. */
export function carryReport(from: string, to: string): void {
  carry(from, to);
  const report = useSends.getState().reports[from];
  if (report) showReport(to, report);
}

interface Place {
  name: string;
  description: string;
  parent: string;
}

interface SaveDialogProps {
  title: string;
  initial: { name: string; description: string; parent: string | null };
  close: (place?: Place) => void;
}

function SaveDialog({ title, initial, close }: SaveDialogProps) {
  const [name, setName] = useState(initial.name);
  const [description, setDescription] = useState(initial.description);
  const [isDescribing, setDescribing] = useState(initial.description !== '');
  return (
    <PlaceDialog
      title={title}
      initial={initial.parent}
      disabled={!name.trim()}
      onClose={() => close()}
      onSubmit={(parent) => close({ name: name.trim(), description, parent })}
    >
      <TextField label={t('Name')} value={name} onChange={setName} autoFocus selectOnFocus />
      {isDescribing ? (
        <TextArea
          label={t('Description')}
          placeholder={t('Markdown is supported')}
          value={description}
          onChange={setDescription}
          // With a description already there, focus stays in the name field.
          autoFocus={!initial.description}
        />
      ) : (
        <Button
          size="sm"
          variant="ghost"
          className={styles.add}
          onClick={() => setDescribing(true)}
        >
          {t('Add description')}
        </Button>
      )}
    </PlaceDialog>
  );
}

/** For an item deleted from disk while it had unsaved text. */
export function keepAsNew(id: string): void {
  const isRequest = docOf(id)?.doc.kind === 'request';
  detachDoc(id);
  toast(isRequest ? t('Kept as an unsaved request') : t('Kept as an unsaved item'));
}
