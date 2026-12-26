import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { PlacePicker } from '@/shell/PlacePicker';
import { LAST_PLACE } from '@/shell/saving';
import { suggestName } from '@/state/drafts';
import { recall, remember } from '@/state/memory';
import { nodeOf } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { saveSends } from '../parts/history';
import { attempt } from '../parts/items';

interface Answer {
  parent: string;
  name: string | null;
}

/** Hỏi chỗ lưu rồi lưu các lần gửi thành request trong collection. */
export async function askAndSave(ids: number[]): Promise<void> {
  const [first] = ids;
  if (first === undefined) return;
  const sent = await attempt(t('Chưa mở được lần gửi này'), () =>
    call('history.request', { id: first }),
  );
  if (!sent) return;
  const name = ids.length === 1 ? suggestName(sent.doc) : null;
  const near = nodeOf(sent.entry.item)?.parent ?? sent.parent;
  const answer = await openDialog<Answer>((close) => (
    <SaveDialog
      count={ids.length}
      initial={{ name, parent: near ?? recall<string | null>(LAST_PLACE, null) }}
      close={close}
    />
  ));
  if (!answer) return;
  remember(LAST_PLACE, answer.parent);
  await saveSends(ids, { parent: answer.parent }, answer.name ?? undefined);
}

interface Props {
  count: number;
  /** `name` là `null` khi lưu nhiều cái, lúc đó mỗi request giữ tên của nó. */
  initial: { name: string | null; parent: string | null };
  close: (answer?: Answer) => void;
}

function SaveDialog({ count, initial, close }: Props) {
  const [name, setName] = useState(initial.name);
  const [chosen, setChosen] = useState(initial.parent);
  const parent = nodeOf(chosen) ? chosen : null;
  return (
    <Dialog
      title={name === null ? t('Lưu {count} request vào collection', { count }) : t('Lưu request')}
      size="md"
      submitLabel={t('Lưu')}
      submitDisabled={!parent || name?.trim() === ''}
      onClose={() => close()}
      onSubmit={() => parent && close({ parent, name: name?.trim() ?? null })}
    >
      {name !== null && (
        <TextField label={t('Tên')} value={name} onChange={setName} autoFocus selectOnFocus />
      )}
      <PlacePicker value={parent} onChange={setChosen} />
    </Dialog>
  );
}
