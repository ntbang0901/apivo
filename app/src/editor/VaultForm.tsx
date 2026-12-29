import { type FormEvent, type Ref, useEffect, useImperativeHandle, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { askToSignIn, needsSignIn, useKeystoreList } from '@/state/keystore';
import { askForVaultItem, readVault, withVault } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { Button } from '@/ui/Button';
import { SecretField } from '@/ui/SecretField';
import { toast, toastError } from '@/ui/toast';
import type { Keep } from './VariableCard';
import styles from './VariableCard.module.css';

interface Props {
  name: string;
  /** Missing while the vault has no such item. */
  item: VaultItemView | undefined;
  editNow: boolean;
  typed: Ref<Keep>;
  onDone: () => void;
}

/** View, set or add the missing item without leaving the field being typed in. */
export function VaultForm({ name, item, editNow, typed, onDone }: Props) {
  const [text, setText] = useState('');
  const [isTouched, setTouched] = useState(false);
  const [seen, setSeen] = useState(false);
  const has = item?.hasValue ?? false;
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      return await withVault(work);
    } catch (error) {
      toastError(t("Couldn't set the value"), error);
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
  // Typing a value here removes the link, so an item taken from an external store only shows where it comes
  // from.
  if (item?.store) return <Linked item={item} onDone={onDone} />;
  return (
    <>
      <form className={styles.form} onSubmit={(event) => void submit(event)}>
        <div className={styles.secret}>
          <SecretField
            label={t('Value in the vault')}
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
            placeholder={has ? '••••••' : t('Value')}
          />
        </div>
        <Button type="submit" size="sm" disabled={!isNew}>
          {item ? t('Set') : t('Add to the vault')}
        </Button>
      </form>
      <div className={styles.more}>
        {item && !item.enabled && (
          <Button
            size="sm"
            onClick={() => void attempt(() => call('vault.change', { id: item.id, enabled: true }))}
          >
            {t('Turn on again')}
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
            {t('Fetch from an external store…')}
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
      {t('Open in the vault')}
    </button>
  );
}

/** An item from an external store: where it comes from, how old the held value is, and refresh or sign in. */
function Linked({ item, onDone }: { item: VaultItemView; onDone: () => void }) {
  const { name, place, store, storeName, fetchedAt } = item;
  const source = useKeystoreList()?.find((one) => one.id === store);
  // Sending a request does not change the vault, so the value's age is read again when the card opens.
  useEffect(() => void readVault(), []);
  const from = storeName === null ? t('The store was deleted') : `${storeName} · ${place}`;
  const refresh = async () => {
    try {
      await call('keystore.forget', { id: store ?? '' });
      toast(t('The next send fetches a fresh value from the store'), { kind: 'ok' });
    } catch (error) {
      toastError(t("Couldn't do that"), error);
    }
  };
  return (
    <>
      <p className={styles.from} title={from}>
        {from}
      </p>
      {fetchedAt !== null && (
        <p className={styles.age}>
          {t('Value held since: {time}', { time: formatAgo(fetchedAt) })}
        </p>
      )}
      <div className={styles.more}>
        {source && needsSignIn(source) && (
          <Button size="sm" variant="primary" onClick={() => void askToSignIn(store ?? '')}>
            {t('Sign in')}
          </Button>
        )}
        {storeName !== null && (
          <Button size="sm" onClick={() => void refresh()}>
            {t('Fetch a fresh value')}
          </Button>
        )}
        <OpenInVault name={name} onDone={onDone} />
      </div>
    </>
  );
}
