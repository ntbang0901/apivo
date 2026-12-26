import { useState } from 'react';
import type { Needs } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Environments, missingEnvironments } from './Environments';

/** Thứ sắp dán đến từ workspace khác và dùng biến mà ở đây chưa có: hỏi mang môi trường nào theo. */
export const askEnvironments = (needs: Needs): Promise<string[] | undefined> =>
  openDialog<string[]>((close) => <PasteDialog needs={needs} close={close} />);

function PasteDialog({ needs, close }: { needs: Needs; close: (ids?: string[]) => void }) {
  const [chosen, setChosen] = useState(() => missingEnvironments(needs).map(({ id }) => id));
  return (
    <Dialog
      title={t('Dán từ workspace khác')}
      description={t('Các request này dùng biến của những môi trường mà workspace này chưa có.')}
      submitLabel={t('Dán')}
      onClose={() => close()}
      onSubmit={() => close(chosen)}
    >
      <Environments needs={needs} chosen={chosen} onChange={setChosen} />
    </Dialog>
  );
}
