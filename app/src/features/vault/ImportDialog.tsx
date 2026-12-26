import { useState } from 'react';
import type { OnTaken, VaultImport } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Badge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { attempt } from '../parts/items';
import styles from './dialogs.module.css';

export async function importVault(): Promise<void> {
  await attempt(t('Chưa đọc được file két'), async () => {
    const [path] = await platform.pickFiles({
      title: t('Chọn file két xuất từ s1post hoặc Postman'),
      types: [{ name: 'JSON', extensions: ['json'] }],
    });
    if (!path) return;
    const found = await call('vault.readImport', { path });
    await openDialog<void>((close) => <ImportDialog path={path} first={found} close={close} />);
  });
}

interface Props {
  path: string;
  first: VaultImport;
  close: () => void;
}

function ImportDialog({ path, first, close }: Props) {
  const [found, setFound] = useState(first);
  const [password, setPassword] = useState('');
  const [onTaken, setOnTaken] = useState<OnTaken>('keep');
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { needsPassword, items, skipped } = found;
  const taken = items.filter((item) => item.taken).length;
  const from = { path, ...(password ? { password } : {}) };

  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      if (needsPassword) {
        setFound(await call('vault.readImport', from));
        return;
      }
      const done = await withVault(() => call('vault.import', { ...from, onTaken }));
      if (!done) return;
      close();
      const { added, replaced, kept } = done;
      toast(t('Đã nhập {count} mục vào két', { count: added + replaced }), {
        kind: 'ok',
        description:
          [
            replaced > 0 && t('{count} mục trùng tên đã được thay.', { count: replaced }),
            kept > 0 && t('{count} mục trùng tên giữ nguyên như cũ.', { count: kept }),
          ]
            .filter(Boolean)
            .join(' ') || undefined,
      });
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  if (needsPassword) {
    return (
      <Dialog
        key="password"
        title={t('Mở file két')}
        description={t('File này được mã hóa. Gõ mật khẩu đã đặt lúc xuất.')}
        submitLabel={t('Mở file')}
        submitDisabled={!password}
        busy={busy}
        onClose={close}
        onSubmit={() => void submit()}
      >
        <TextField
          label={t('Mật khẩu của file')}
          type="password"
          value={password}
          onChange={(text) => {
            setPassword(text);
            setProblem(null);
          }}
          error={problem}
        />
      </Dialog>
    );
  }
  return (
    <Dialog
      key="preview"
      size="md"
      title={t('Nhập vào két')}
      submitLabel={t('Nhập {count} mục', {
        count: onTaken === 'keep' ? items.length - taken : items.length,
      })}
      submitDisabled={!items.length || (onTaken === 'keep' && taken === items.length)}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {items.length === 0 && (
        <p className={styles.words}>{t('Trong file không có mục nào nhập được.')}</p>
      )}
      {items.length > 0 && (
        <section className={styles.preview} aria-label={t('Các mục trong file')}>
          <ul>
            {items.map(({ name, hasValue, domains, taken }) => (
              <li key={name}>
                <span className={styles.name} title={name}>
                  {name}
                </span>
                {domains.length > 0 && <span className={styles.aside}>{domains.join(', ')}</span>}
                {!hasValue && <Badge>{t('Chưa có giá trị')}</Badge>}
                {taken && <Badge tone="warn">{t('Trùng tên')}</Badge>}
              </li>
            ))}
          </ul>
        </section>
      )}
      {taken > 0 && (
        <div className={styles.row}>
          <span>{t('{count} mục đã có trong két:', { count: taken })}</span>
          <Segmented
            label={t('Mục trùng tên')}
            value={onTaken}
            options={[
              { value: 'keep', label: t('Giữ bản trong két') },
              { value: 'replace', label: t('Lấy bản trong file') },
            ]}
            onChange={setOnTaken}
          />
        </div>
      )}
      {skipped.length > 0 && (
        <Banner kind="warn">
          {t('{count} dòng không nhập được:', { count: skipped.length })}
          {skipped.map(({ name, reason }, index) => (
            <div key={index}>{name ? `${name}: ${sentence(reason)}` : sentence(reason)}</div>
          ))}
        </Banner>
      )}
    </Dialog>
  );
}
