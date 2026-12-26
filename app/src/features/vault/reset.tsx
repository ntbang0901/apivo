import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { fold } from '@/search/match';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

/** Gõ thiếu dấu hay viết hoa vẫn tính, miễn là đúng câu. */
export const isSame = (typed: string, phrase: string): boolean =>
  fold(typed.trim()) === fold(phrase);

/** `true` khi két đã được đặt lại. */
export async function resetVault(): Promise<boolean> {
  const agreed = await openDialog<boolean>((close) => <Reset close={close} />);
  if (!agreed) return false;
  const done = await attempt(t('Chưa đặt lại được két'), async () => {
    await call('vault.reset');
    return true;
  });
  if (!done) return false;
  toast(t('Đã đặt lại két'), {
    kind: 'ok',
    description: t('Mọi giá trị đã bị xóa. Tên các mục còn đó để điền lại.'),
  });
  return true;
}

function Reset({ close }: { close: (agreed?: boolean) => void }) {
  const [typed, setTyped] = useState('');
  const phrase = t('đặt lại két');
  return (
    <Dialog
      danger
      title={t('Đặt lại két?')}
      submitLabel={t('Xóa mọi giá trị')}
      submitDisabled={!isSame(typed, phrase)}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      <div className={styles.words}>
        <p>
          {t(
            'Mọi giá trị trong két bị xóa hẳn, không lấy lại được. Mật khẩu và mã khôi phục cũng bị bỏ.',
          )}
        </p>
        <p>
          {t('Tên, ghi chú và danh sách máy của từng mục được giữ lại để bạn điền lại giá trị.')}
        </p>
      </div>
      <TextField
        label={t('Gõ “{phrase}” để xác nhận', { phrase })}
        value={typed}
        onChange={setTyped}
      />
    </Dialog>
  );
}
