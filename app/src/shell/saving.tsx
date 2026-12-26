import { useState } from 'react';
import type { RequestDoc } from '@/engine/api';
import { t } from '@/i18n';
import { isUnnamed } from '@/state/blank';
import { detachDoc, docOf, type OpenDoc, placeDoc, revertDoc, saveDoc } from '@/state/docs';
import { recall, remember } from '@/state/memory';
import { showReport, useSends } from '@/state/send';
import { replaceTab } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { PlacePicker } from './PlacePicker';

/** Nơi lưu lần trước, để lần sau khỏi phải chọn lại. */
export const LAST_PLACE = 'last place';

/** Lưu phần tử đang mở. Trả về ID của nó sau khi lưu, hoặc `null` khi chưa lưu được. */
export async function save(id: string): Promise<string | null> {
  try {
    const result = await saveDoc(id);
    if (result === 'saved') return id;
    if (result === 'unplaced') return await saveAs(id);
    return (await settleConflict(id)) ? id : null;
  } catch (error) {
    toastError(t('Chưa lưu được'), error);
    return null;
  }
}

/** Hỏi tên và chỗ lưu, rồi chuyển tab sang bản vừa lưu. */
export async function saveAs(id: string): Promise<string | null> {
  const open = docOf(id);
  if (open?.doc.kind !== 'request') return null;
  const initial = {
    name: shownName(open),
    parent: nodeOf(id)?.parent ?? open.parent ?? recall<string | null>(LAST_PLACE, null),
  };
  const answer = await openDialog<Place>((close) => <SaveDialog initial={initial} close={close} />);
  if (!answer) return null;
  try {
    const placed = await placeDoc(id, answer.parent, answer.name);
    remember(LAST_PLACE, answer.parent);
    const report = useSends.getState().reports[id];
    if (report) showReport(placed, report);
    replaceTab({ type: 'item', id }, { type: 'item', id: placed });
    return placed;
  } catch (error) {
    toastError(t('Chưa lưu được'), error);
    return null;
  }
}

/** Tên hiện cho người dùng ở mọi nơi: trên tab, đầu trang và trong hộp thoại. */
export const shownName = ({ doc, saved }: OpenDoc): string =>
  doc.kind === 'request' && !saved ? suggestName(doc) : doc.name;

/** Request chưa đặt tên thì lấy phần đường dẫn của URL làm tên. */
export function suggestName({ name, url }: RequestDoc): string {
  if (!isUnnamed(name)) return name;
  const address = url.trim().replace(/^[a-z][\w+.-]*:\/\//i, '');
  const slash = address.indexOf('/');
  const path = slash < 0 ? '' : address.slice(slash).replace(/\/+$/, '');
  return path || address || t('Request mới');
}

interface Place {
  name: string;
  parent: string;
}

interface SaveDialogProps {
  initial: { name: string; parent: string | null };
  close: (place?: Place) => void;
}

function SaveDialog({ initial, close }: SaveDialogProps) {
  const [name, setName] = useState(initial.name);
  const [chosen, setChosen] = useState(initial.parent);
  const parent = nodeOf(chosen) ? chosen : null;
  return (
    <Dialog
      title={t('Lưu request')}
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

type Settled = 'mine' | 'theirs';

/** File đã bị sửa từ ngoài app: người dùng chọn giữ bản nào. */
async function settleConflict(id: string): Promise<boolean> {
  const name = docOf(id)?.doc.name ?? '';
  const answer = await openDialog<Settled>((close) => (
    <Dialog
      title={t('“{name}” vừa bị sửa ở ngoài app', { name })}
      description={t(
        'File trên máy đã khác với bản bạn mở lúc đầu, có thể do Git hoặc do một chương trình khác.',
      )}
      submitLabel={t('Ghi đè bằng bản của tôi')}
      danger
      extra={<Button onClick={() => close('theirs')}>{t('Lấy bản trong file')}</Button>}
      onClose={() => close()}
      onSubmit={() => close('mine')}
    />
  ));
  if (answer === 'mine') return (await saveDoc(id, true)) === 'saved';
  if (answer === 'theirs') await revertDoc(id);
  return answer === 'theirs';
}

/** Dành cho phần tử đã bị xóa khỏi ổ đĩa trong lúc còn chữ chưa lưu. */
export function keepAsNew(id: string): void {
  detachDoc(id);
  toast(t('Đã giữ lại thành request chưa lưu'));
}
