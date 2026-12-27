import { useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';
import { isSame } from './reset';

/** Thiếu `password` là ghi giá trị ra thành chữ đọc được. */
interface Choice {
  password?: string;
}

/** Thiếu `items` là cả két. */
export async function exportVault(items?: VaultItemView[]): Promise<void> {
  const choice = await openDialog<Choice>((close) => (
    <ExportDialog count={items?.length ?? null} close={close} />
  ));
  if (!choice) return;
  await attempt(t('Chưa xuất được két'), async () => {
    const path = await platform.pickSavePath({
      title: t('Xuất két thành file'),
      name: choice.password ? t('ket-bi-mat.json') : t('ket-bi-mat-khong-ma-hoa.json'),
    });
    if (!path) return;
    const how = choice.password ? { password: choice.password } : { plain: true };
    const ids = items ? { ids: items.map(({ id }) => id) } : {};
    const done = await withVault(() => call('vault.export', { path, ...how, ...ids }));
    if (!done) return;
    const advice = choice.password
      ? t('Nhớ mật khẩu của file. Mất mật khẩu thì không mở lại được file này.')
      : t('File này chứa giá trị thật. Dùng xong hãy xóa nó.');
    const skipped = done.linked
      ? t('{count} mục lấy từ kho ngoài không nằm trong file.', { count: done.linked })
      : '';
    toast(t('Đã xuất {count} mục', { count: done.count }), {
      kind: choice.password && !done.linked ? 'ok' : 'warn',
      description: [skipped, advice].filter(Boolean).join(' '),
      action: { label: t('Hiện file'), run: () => void platform.reveal(path) },
    });
  });
}

function ExportDialog({
  count,
  close,
}: {
  count: number | null;
  close: (choice?: Choice) => void;
}) {
  const [kind, setKind] = useState<'sealed' | 'plain'>('sealed');
  const [password, setPassword] = useState('');
  const [again, setAgain] = useState('');
  const [typed, setTyped] = useState('');
  const phrase = t('không mã hóa');
  const isSealed = kind === 'sealed';
  const isReady = isSealed ? password !== '' && password === again : isSame(typed, phrase);
  return (
    <Dialog
      title={count === null ? t('Xuất két') : t('Xuất {count} mục trong két', { count })}
      submitLabel={t('Chọn nơi lưu…')}
      submitDisabled={!isReady}
      danger={!isSealed}
      onClose={() => close()}
      onSubmit={() => close(isSealed ? { password } : {})}
    >
      <div className={styles.row}>
        <Segmented
          label={t('Cách ghi file')}
          value={kind}
          options={[
            { value: 'sealed', label: t('Mã hóa bằng mật khẩu') },
            { value: 'plain', label: t('Không mã hóa') },
          ]}
          onChange={setKind}
        />
      </div>
      {isSealed ? (
        <>
          <p className={styles.words}>{t('Máy nhận cần {app} và mật khẩu này để mở file.')}</p>
          <TextField
            key="password"
            label={t('Mật khẩu của file')}
            type="password"
            autoComplete="new-password"
            value={password}
            onChange={setPassword}
          />
          <TextField
            label={t('Gõ lại mật khẩu')}
            type="password"
            autoComplete="new-password"
            value={again}
            onChange={setAgain}
            error={again && again !== password ? t('Hai lần gõ khác nhau') : null}
          />
        </>
      ) : (
        <>
          <Banner kind="warn">
            {t(
              'Mọi giá trị nằm trong file dưới dạng chữ thường. Ai có file, kể cả app sao lưu hay đồng bộ thư mục, đều đọc được.',
            )}
          </Banner>
          <TextField
            key="phrase"
            label={t('Gõ “{phrase}” để xác nhận', { phrase })}
            value={typed}
            onChange={setTyped}
          />
        </>
      )}
    </Dialog>
  );
}
