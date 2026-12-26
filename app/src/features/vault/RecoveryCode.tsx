import { Copy, Download } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Checkbox } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

/** Mã chỉ có mặt ở đây, đóng hộp này rồi thì app cũng không biết nó là gì. */
export async function showCode(code: string): Promise<void> {
  await openDialog<void>((close) => <RecoveryCode code={code} close={close} />);
}

function RecoveryCode({ code, close }: { code: string; close: () => void }) {
  const [kept, setKept] = useState(false);
  const save = () =>
    attempt(t('Chưa lưu được'), async () => {
      const path = await platform.pickSavePath({
        title: t('Lưu mã khôi phục'),
        name: t('ma-khoi-phuc-ket.txt'),
      });
      if (!path) return;
      await call('vault.saveCode', { path, text: contentOf(code) });
      setKept(true);
      toast(t('Đã lưu mã khôi phục'), { kind: 'ok', description: path });
    });
  return (
    <Dialog
      title={t('Mã khôi phục của két')}
      description={t(
        'Quên mật khẩu thì chỉ còn mã này mở được két. Cất nó ở chỗ khác ngoài máy này. App không giữ lại và không hiện lại lần nữa.',
      )}
      submitLabel={t('Xong')}
      submitDisabled={!kept}
      onClose={close}
      onSubmit={close}
    >
      <output className={styles.code} aria-label={t('Mã khôi phục')}>
        {code}
      </output>
      <div className={styles.row}>
        <Button icon={Copy} onClick={() => void copyText(code, t('Đã chép mã khôi phục'))}>
          {t('Chép mã')}
        </Button>
        <Button icon={Download} onClick={() => void save()}>
          {t('Lưu thành file…')}
        </Button>
      </div>
      <Checkbox label={t('Tôi đã cất mã này')} checked={kept} onChange={setKept} />
    </Dialog>
  );
}

const contentOf = (code: string) =>
  [
    t('Mã khôi phục của két bí mật trong s1post'),
    '',
    code,
    '',
    t('Ai có mã này và máy của bạn thì mở được két. Tạo mã mới là mã này hết dùng được.'),
    '',
  ].join('\n');
