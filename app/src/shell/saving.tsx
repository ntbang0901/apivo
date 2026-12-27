import { useState } from 'react';
import type { Spot } from '@/engine/api';
import { t } from '@/i18n';
import { blockedSave, detachDoc, docOf, forgetDoc, placeDoc, saveDoc } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { recall, remember } from '@/state/memory';
import { carry, showReport, useSends } from '@/state/send';
import { allTabs, replaceTab } from '@/state/tabs';
import { isItem, nodeOf, useTree } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { settleConflict } from './conflict';
import { PlacePicker } from './PlacePicker';
import { itemKindOf } from './registry';

/** Nơi lưu lần trước, để lần sau khỏi phải chọn lại. */
export const LAST_PLACE = 'last place';

/** Lưu phần tử đang mở. Trả về ID của nó sau khi lưu, hoặc `null` khi chưa lưu được. */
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
    toastError(t('Chưa lưu được'), error);
    return null;
  }
}

/** Hỏi tên và chỗ lưu, rồi chuyển tab sang bản vừa lưu. */
export async function saveAs(id: string): Promise<string | null> {
  const open = docOf(id);
  if (!open || !isItem(open.doc.kind)) return null;
  const isRequest = open.doc.kind === 'request';
  const title = isRequest ? t('Lưu request') : t('Lưu mục');
  const initial = {
    name: shownName(open),
    parent: nodeOf(id)?.parent ?? open.parent ?? recall<string | null>(LAST_PLACE, null),
  };
  const answer = await openDialog<Place>((close) => (
    <SaveDialog title={title} initial={initial} close={close} />
  ));
  if (!answer) return null;
  try {
    const placed = await placeAt(id, { parent: answer.parent }, answer.name);
    remember(LAST_PLACE, answer.parent);
    return placed;
  } catch (error) {
    toastError(t('Chưa lưu được'), error);
    return null;
  }
}

/** Đặt một mục vào cây. Tab và response đang xem của nó, nếu có, đi theo sang bản vừa lưu. */
export async function placeAt(id: string, place: Spot, name: string): Promise<string> {
  const kind = itemKindOf(docOf(id)?.doc.kind);
  const placed = await placeDoc(id, place, name);
  carryReport(id, placed);
  kind?.moved?.(id, placed);
  const isMoved = replaceTab({ type: 'item', id }, { type: 'item', id: placed });
  const isShown = isMoved || allTabs().some((tab) => itemOf(tab) === placed);
  if (!isShown) forgetDoc(placed);
  return placed;
}

/** Request vừa mang ID khác, còn response đang xem thì vẫn là của nó. */
export function carryReport(from: string, to: string): void {
  carry(from, to);
  const report = useSends.getState().reports[from];
  if (report) showReport(to, report);
}

interface Place {
  name: string;
  parent: string;
}

interface SaveDialogProps {
  title: string;
  initial: { name: string; parent: string | null };
  close: (place?: Place) => void;
}

function SaveDialog({ title, initial, close }: SaveDialogProps) {
  const [name, setName] = useState(initial.name);
  const [chosen, setChosen] = useState(initial.parent);
  // Collection vừa tạo ngay trong hộp thoại phải một lúc mới có trong cây, nên phải theo dõi cây.
  const parent = useTree(({ nodes }) => (chosen && nodes[chosen] ? chosen : null));
  return (
    <Dialog
      title={title}
      size="md"
      submitLabel={t('Lưu')}
      submitDisabled={!name.trim() || !parent}
      onClose={() => close()}
      onSubmit={() => parent && close({ name: name.trim(), parent })}
    >
      <TextField label={t('Tên')} value={name} onChange={setName} autoFocus selectOnFocus />
      <PlacePicker value={parent} onChange={setChosen} />
    </Dialog>
  );
}

/** Dành cho phần tử đã bị xóa khỏi ổ đĩa trong lúc còn chữ chưa lưu. */
export function keepAsNew(id: string): void {
  const isRequest = docOf(id)?.doc.kind === 'request';
  detachDoc(id);
  toast(isRequest ? t('Đã giữ lại thành request chưa lưu') : t('Đã giữ lại thành mục chưa lưu'));
}
