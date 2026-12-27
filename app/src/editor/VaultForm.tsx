import { type FormEvent, type Ref, useEffect, useImperativeHandle, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { askToSignIn, useKeystoreList } from '@/state/keystore';
import { askForVaultItem, readVault, withVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button } from '@/ui/Button';
import { SecretField } from '@/ui/SecretField';
import { toast, toastError } from '@/ui/toast';
import type { Keep } from './VariableCard';
import styles from './VariableCard.module.css';

interface Props {
  name: string;
  /** Thiếu khi trong két chưa có mục này. */
  item: VaultItemView | undefined;
  editNow: boolean;
  typed: Ref<Keep>;
  onDone: () => void;
}

/** Xem, đặt giá trị hay thêm mục còn thiếu mà không phải rời ô đang gõ. */
export function VaultForm({ name, item, editNow, typed, onDone }: Props) {
  const [text, setText] = useState('');
  const [isTouched, setTouched] = useState(false);
  const [seen, setSeen] = useState(false);
  const has = item?.hasValue ?? false;
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      return await withVault(work);
    } catch (error) {
      toastError(t('Chưa đặt được giá trị'), error);
      return undefined;
    }
  };
  const show = async (next: boolean) => {
    if (next && has && item && !isTouched) {
      const saved = await attempt(() => call('vault.reveal', { id: item.id }));
      if (typeof saved !== 'string') return;
      setText(saved);
    }
    if (!next && !isTouched) setText('');
    setSeen(next);
  };
  const isNew = isTouched && text !== '';
  const save = () =>
    attempt(async () => {
      if (item) await call('vault.setValue', { id: item.id, value: text });
      else await call('vault.add', { name, value: text });
      return true;
    });
  useImperativeHandle<Keep, Keep>(typed, () => (isNew ? () => void save() : null));
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (isNew && (await save())) onDone();
  };
  // Gõ giá trị vào ô này sẽ gỡ liên kết, nên mục lấy từ kho chỉ hiện chỗ lấy.
  if (item?.store) return <Linked item={item} onDone={onDone} />;
  return (
    <>
      <form className={styles.form} onSubmit={(event) => void submit(event)}>
        <div className={styles.secret}>
          <SecretField
            label={t('Giá trị trong két')}
            showLabel={false}
            size="sm"
            value={text}
            onChange={(next) => {
              setText(next);
              setTouched(true);
            }}
            seen={seen}
            onSeen={(next) => void show(next)}
            firstFocus={editNow}
            placeholder={has ? '••••••' : t('Giá trị')}
          />
        </div>
        <Button type="submit" size="sm" disabled={!isNew}>
          {item ? t('Đặt') : t('Thêm vào két')}
        </Button>
      </form>
      <div className={styles.more}>
        {item && !item.enabled && (
          <Button
            size="sm"
            onClick={() => void attempt(() => call('vault.change', { id: item.id, enabled: true }))}
          >
            {t('Bật lại')}
          </Button>
        )}
        {item ? (
          <OpenInVault name={name} onDone={onDone} />
        ) : (
          <button
            type="button"
            className={styles.link}
            onClick={() => {
              onDone();
              void askForVaultItem({ name, external: true });
            }}
          >
            {t('Lấy từ kho ngoài…')}
          </button>
        )}
      </div>
    </>
  );
}

function OpenInVault({ name, onDone }: { name: string; onDone: () => void }) {
  return (
    <button
      type="button"
      className={styles.link}
      onClick={() => {
        openVault(name);
        onDone();
      }}
    >
      {t('Mở trong két')}
    </button>
  );
}

/** Mục lấy từ kho ngoài: lấy từ đâu, giá trị đang giữ cũ chừng nào, và làm mới hay đăng nhập. */
function Linked({ item, onDone }: { item: VaultItemView; onDone: () => void }) {
  const { name, place, store, storeName, fetchedAt } = item;
  const state = useKeystoreList()?.find((one) => one.id === store)?.state.type;
  // Gửi request không làm két đổi, nên tuổi của giá trị phải đọc lại lúc mở thẻ.
  useEffect(() => void readVault(), []);
  const from = storeName === null ? t('Kho đã bị xóa') : `${storeName} · ${place}`;
  const refresh = async () => {
    try {
      await call('keystore.forget', { id: store ?? '' });
      toast(t('Lần gửi sau lấy giá trị mới từ kho'), { kind: 'ok' });
    } catch (error) {
      toastError(t('Chưa làm được'), error);
    }
  };
  return (
    <>
      <p className={styles.from} title={from}>
        {from}
      </p>
      {fetchedAt !== null && (
        <p className={styles.age}>
          {t('Giá trị đang giữ lấy lúc: {time}', { time: formatAgo(fetchedAt) })}
        </p>
      )}
      <div className={styles.more}>
        {storeName !== null && state === 'signedOut' && (
          <Button size="sm" variant="primary" onClick={() => void askToSignIn(store ?? '')}>
            {t('Đăng nhập')}
          </Button>
        )}
        {storeName !== null && (
          <Button size="sm" onClick={() => void refresh()}>
            {t('Lấy giá trị mới')}
          </Button>
        )}
        <OpenInVault name={name} onDone={onDone} />
      </div>
    </>
  );
}
