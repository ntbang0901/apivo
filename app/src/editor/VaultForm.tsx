import { type FormEvent, type Ref, useImperativeHandle, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button } from '@/ui/Button';
import { SecretField } from '@/ui/SecretField';
import { toastError } from '@/ui/toast';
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
        {item && (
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
        )}
      </div>
    </>
  );
}
