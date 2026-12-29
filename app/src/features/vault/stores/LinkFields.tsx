import { CircleCheck, FlaskConical, FolderSearch } from 'lucide-react';
import { useId, useState } from 'react';
import type { KeystoreView } from '@/engine/api';
import { call, EngineError, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { useKeystoreList } from '@/state/keystore';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { withStore } from './actions';
import { browseForPlace } from './BrowseDialog';
import { fieldPlace } from './draft';
import { kindName, placeExample } from './kinds';
import { Mount } from './Mount';
import { addStore } from './StoreDialog';
import styles from './stores.module.css';

const NEW = '__new';

interface Props {
  /** ID of the chosen connection. */
  store: string | null;
  place: string;
  onStore: (id: string | null) => void;
  onPlace: (place: string) => void;
}

/** Choose a store and point at the right place in it. */
export function LinkFields({ store, place, onStore, onPlace }: Props) {
  const list = useKeystoreList() ?? [];
  const chosen = list.find((one) => one.id === store);
  const id = useId();
  const connect = async () => {
    const added = await addStore();
    if (added) onStore(added);
  };
  return (
    <>
      <Field id={id} label={t('Connection')}>
        <Select
          id={id}
          label={t('Connection')}
          value={chosen?.id ?? ''}
          display={chosen ? undefined : t('Choose a store')}
          options={[
            ...list.map(({ id, name, config }) => ({
              value: id,
              label: name,
              description: kindName(config.kind),
            })),
            { value: NEW, label: t('Connect a new store…') },
          ]}
          onChange={(value) => (value === NEW ? void connect() : onStore(value || null))}
        />
      </Field>
      {chosen && <PlaceField key={chosen.id} store={chosen} place={place} onPlace={onPlace} />}
    </>
  );
}

type Tried =
  | { type: 'read'; length: number }
  | { type: 'pick'; fields: string[]; place: string }
  | { type: 'mount'; message: string }
  | { type: 'failed'; message: string };

function PlaceField({
  store,
  place,
  onPlace,
}: {
  store: KeystoreView;
  place: string;
  onPlace: (place: string) => void;
}) {
  const [tried, setTried] = useState<Tried | null>(null);
  const [busy, setBusy] = useState(false);
  const { kind } = store.config;
  const change = (next: string) => {
    onPlace(next);
    setTried(null);
  };
  const attempt = async (text: string) => {
    setBusy(true);
    setTried(null);
    try {
      const found = await withStore(() => call('vault.tryPlace', { store: store.id, place: text }));
      if (!found) return;
      // The app just learned which mount holds the secret: write the full form so it need not ask again.
      onPlace(found.place);
      setTried(
        found.length === null
          ? { type: 'pick', fields: found.fields, place: found.place }
          : { type: 'read', length: found.length },
      );
    } catch (error) {
      const isMount =
        error instanceof EngineError &&
        (error.detail as { trouble?: string } | null)?.trouble === 'mount';
      setTried({ type: isMount ? 'mount' : 'failed', message: errorMessage(error) });
    } finally {
      setBusy(false);
    }
  };
  const browse = async () => {
    const picked = await browseForPlace(store);
    if (picked !== null) change(picked);
  };
  return (
    <>
      <TextField
        label={t('Location in the store')}
        value={place}
        onChange={change}
        mono
        placeholder={placeExample(kind)}
        hint={hintOf(kind)}
      />
      <div className={styles.row}>
        {kind !== 'command' && (
          <Button size="sm" icon={FolderSearch} onClick={() => void browse()}>
            {t('Browse…')}
          </Button>
        )}
        <Button
          size="sm"
          icon={FlaskConical}
          busy={busy}
          disabled={!place.trim()}
          onClick={() => void attempt(place)}
        >
          {t('Try fetching')}
        </Button>
        {tried?.type === 'read' && (
          <span className={styles.got} role="status">
            <CircleCheck size={14} aria-hidden />
            {t('Fetched, {count} characters', { count: tried.length })}
          </span>
        )}
      </div>
      {tried?.type === 'failed' && <Banner kind="error">{tried.message}</Banner>}
      {tried?.type === 'pick' && (
        <div className={styles.pick} role="status">
          <span>{t('This secret has several fields. Choose one:')}</span>
          <div className={styles.row}>
            {tried.fields.map((field) => (
              <Button
                key={field}
                size="sm"
                onClick={() => void attempt(fieldPlace(tried.place, field))}
              >
                {field}
              </Button>
            ))}
          </div>
        </div>
      )}
      {tried?.type === 'mount' && (
        <>
          <Banner kind="warn">{tried.message}</Banner>
          <Mount place={place} onPlace={change} />
        </>
      )}
    </>
  );
}

const hintOf = (kind: KeystoreView['config']['kind']): string =>
  ({
    hashiCorp: t('The secret path, then #field-name. Add ?version=2 for an older version.'),
    aws: t('Name or ARN, then #field-name if the value is JSON. ssm:/path for Parameter Store.'),
    onePassword: t('The op://… address that the 1Password app copies with Copy Secret Reference.'),
    command: t('The text put into the {place} slot of the command line.', { place: '{name}' }),
  })[kind];
