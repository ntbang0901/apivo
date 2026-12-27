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
 * File và bản đang sửa khác nhau ở cùng một chỗ: cho xem hai bản và để người dùng chọn. Trả về
 * `false` khi họ đóng hộp thoại mà chưa chọn, hoặc đã sang workspace khác.
 */
export async function settleConflict(id: string): Promise<boolean> {
  const workspace = currentWorkspace();
  let found = await readBoth(id);
  let answer: Answer | undefined = 'mine';
  // Trong lúc đó file có thể đã được sửa lại cho hết đụng nhau.
  while (found?.conflicts.length) {
    const shown: Reconciled = found;
    answer = await openDialog<Answer>((close) => <Conflict id={id} found={shown} close={close} />);
    if (!answer || workspace !== currentWorkspace()) return false;
    // Hộp thoại để mở bao lâu cũng được, nên bản vừa chọn có thể không còn là bản trong file.
    found = await readBoth(id);
    if (found?.revision === shown.revision) break;
    toast(t('File vừa bị sửa thêm lần nữa, bạn xem lại hai bản nhé'));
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
    toast(t('Đã lấy bản trong file'), {
      kind: 'ok',
      action: { label: t('Hoàn tác'), run: () => editDoc(id, mine) },
    });
  }
  return true;
}

/** Bản đang sửa, bản trong file ngay lúc này, và những chỗ hai bên đụng nhau. */
async function readBoth(id: string): Promise<Reconciled | null> {
  const open = docOf(id);
  if (!open?.saved) return null;
  return call('item.reconcile', { id, base: open.saved.doc, mine: open.doc });
}

export function openConflict(id: string): void {
  settleConflict(id).catch((error) => toastError(t('Chưa lưu được'), error));
}

/**
 * Bản của người dùng thành một mục riêng, đứng ngay sau mục gốc. `false` khi bản đó chưa được ghi
 * vào file.
 */
async function saveBeside(id: string, mine: Doc): Promise<boolean> {
  const parent = nodeOf(id)?.parent;
  const place = parent ? { parent, index: (nodeOf(parent)?.children.indexOf(id) ?? 0) + 1 } : {};
  const doc: Doc = { ...mine, name: t('{name} (bản của tôi)', { name: mine.name }).trim() };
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
        mine: { title: t('Bản của tôi'), text: mine },
        theirs: { title: t('Bản trong file'), text: theirs },
        hidden,
      });
    };
    call('item.compare', { mine: doc, theirs, reveal })
      .then(show)
      .catch((error) => toastError(t('Chưa so được hai bản'), error));
    return () => {
      stale = true;
    };
  }, [doc, theirs, reveal]);
  return (
    <Dialog
      title={t('“{name}” vừa bị sửa ở ngoài app', { name: nameOf({ id, name: doc.name }) })}
      description={t(
        'Hai bên cùng sửa: {parts}. Những chỗ khác đã được ghép sẵn vào bản của bạn. Bản bạn chọn sẽ nằm trong file.',
        { parts: conflicts.map(partName).join(', ') },
      )}
      size="full"
      submitLabel={t('Giữ bản của tôi')}
      extra={
        <>
          <Button onClick={() => close('theirs')}>{t('Lấy bản trong file')}</Button>
          {isItem(doc.kind) && (
            <Button onClick={() => close('both')}>
              {doc.kind === 'request'
                ? t('Lưu bản của tôi thành request mới')
                : t('Lưu bản của tôi thành mục mới')}
            </Button>
          )}
        </>
      }
      onClose={() => close()}
      // File đã thành một loại khác thì không ghi đè được, chỉ còn lấy nó hoặc giữ cả hai.
      onSubmit={doc.kind === theirs.kind ? () => close('mine') : undefined}
    >
      <div className={styles.compare}>
        {sides && <CompareView left={sides.mine} right={sides.theirs} />}
      </div>
      {sides?.hidden && (
        <Checkbox label={t('Hiện cả giá trị bí mật')} checked={reveal} onChange={setReveal} />
      )}
    </Dialog>
  );
}
