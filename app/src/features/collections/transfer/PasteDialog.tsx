import { useState } from 'react';
import type { Needs } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Environments, missingEnvironments } from './Environments';
import styles from './transfer.module.css';

/** Có gì cần người dùng biết hay chọn trước khi dán từ workspace khác không. */
export const mustAsk = (needs: Needs): boolean =>
  missingEnvironments(needs).length > 0 || needs.unsaved.length > 0;

/** Trả về những môi trường được chép theo, hoặc `undefined` khi người dùng đổi ý. */
export const askBeforePaste = (needs: Needs): Promise<string[] | undefined> =>
  openDialog<string[]>((close) => <PasteDialog needs={needs} close={close} />);

const SHOWN = 5;

const quoted = (names: string[]) =>
  names
    .slice(0, SHOWN)
    .map((name) => `“${name}”`)
    .join(', ') + (names.length > SHOWN ? '…' : '');

function PasteDialog({ needs, close }: { needs: Needs; close: (ids?: string[]) => void }) {
  const [chosen, setChosen] = useState(() => missingEnvironments(needs).map(({ id }) => id));
  const { unsaved } = needs;
  return (
    <Dialog
      title={t('Dán từ workspace khác')}
      description={
        missingEnvironments(needs).length > 0 &&
        t('Thứ sắp dán dùng tới những môi trường mà workspace này chưa có.')
      }
      submitLabel={t('Dán')}
      onClose={() => close()}
      onSubmit={() => close(chosen)}
    >
      {unsaved.length > 0 && (
        <p className={styles.note}>
          {t(
            'Còn chữ chưa lưu ở {names}. Bản được dán là bản đã lưu, chữ chưa lưu vẫn ở lại workspace kia.',
            { names: quoted(unsaved) },
          )}
        </p>
      )}
      <Environments needs={needs} chosen={chosen} onChange={setChosen} />
    </Dialog>
  );
}
