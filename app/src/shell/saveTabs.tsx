import { useState } from 'react';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { isDraft, shownName } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { recall, remember } from '@/state/memory';
import type { TabData } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { PlacePicker } from './PlacePicker';
import { LAST_PLACE, placeAt, save } from './saving';

/** Lưu nhiều tab một lượt, tab vẫn mở. Request chưa có chỗ thì hỏi chỗ một lần cho cả nhóm. */
export async function saveTabs(tabs: TabData[]): Promise<void> {
  const ids = [...new Set(tabs.flatMap((tab) => itemOf(tab) ?? []))];
  const unplaced = ids.filter((id) => isDraft(docOf(id)));
  let parent: string | undefined;
  if (unplaced.length) {
    parent = await openDialog<string>((close) => (
      <AskPlace count={unplaced.length} close={close} />
    ));
    if (!parent) return;
    remember(LAST_PLACE, parent);
  }
  let saved = 0;
  for (const id of ids) {
    const open = docOf(id);
    if (!isDraft(open)) {
      if (await save(id)) saved++;
      continue;
    }
    try {
      await placeAt(id, { parent: parent ?? '' }, shownName(open));
      saved++;
    } catch (error) {
      toastError(t('Chưa lưu được'), error);
    }
  }
  if (saved) toast(t('Đã lưu {count} tab', { count: saved }), { kind: 'ok' });
}

function AskPlace({ count, close }: { count: number; close: (parent?: string) => void }) {
  const [chosen, setChosen] = useState(() => recall<string | null>(LAST_PLACE, null));
  // Collection vừa tạo ngay trong hộp thoại phải một lúc mới có trong cây, nên phải theo dõi cây.
  const parent = useTree(({ nodes }) => (chosen && nodes[chosen] ? chosen : null));
  return (
    <Dialog
      title={t('Lưu request chưa lưu vào đâu?')}
      description={t('{count} request chưa nằm trong collection nào sẽ vào chỗ bạn chọn.', {
        count,
      })}
      size="md"
      submitLabel={t('Lưu')}
      submitDisabled={!parent}
      onClose={() => close()}
      onSubmit={() => parent && close(parent)}
    >
      <PlacePicker value={parent} onChange={setChosen} />
    </Dialog>
  );
}
