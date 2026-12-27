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
import { fieldPlace, kindName, placeExample } from './draft';
import { addStore } from './StoreDialog';
import styles from './stores.module.css';

const NEW = '__new';

interface Props {
  /** ID của kết nối đang chọn. */
  store: string | null;
  place: string;
  onStore: (id: string | null) => void;
  onPlace: (place: string) => void;
}

/** Chọn kho và chỉ vào đúng chỗ trong đó. */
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
      <Field id={id} label={t('Kết nối')}>
        <Select
          id={id}
          label={t('Kết nối')}
          value={chosen?.id ?? ''}
          display={chosen ? undefined : t('Chọn kho')}
          options={[
            ...list.map(({ id, name, config }) => ({
              value: id,
              label: name,
              description: kindName(config.kind),
            })),
            { value: NEW, label: t('Nối kho mới…') },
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
      // App vừa biết secret nằm ở mount nào: ghi dạng đủ để lần sau khỏi hỏi.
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
        label={t('Chỗ lấy trong kho')}
        value={place}
        onChange={change}
        mono
        placeholder={placeExample(kind)}
        hint={hintOf(kind)}
      />
      <div className={styles.row}>
        {kind !== 'command' && (
          <Button size="sm" icon={FolderSearch} onClick={() => void browse()}>
            {t('Duyệt…')}
          </Button>
        )}
        <Button
          size="sm"
          icon={FlaskConical}
          busy={busy}
          disabled={!place.trim()}
          onClick={() => void attempt(place)}
        >
          {t('Thử lấy')}
        </Button>
        {tried?.type === 'read' && (
          <span className={styles.got} role="status">
            <CircleCheck size={14} aria-hidden />
            {t('Lấy được, {count} ký tự', { count: tried.length })}
          </span>
        )}
      </div>
      {tried?.type === 'failed' && <Banner kind="error">{tried.message}</Banner>}
      {tried?.type === 'pick' && (
        <div className={styles.pick} role="status">
          <span>{t('Secret này có nhiều trường. Chọn một:')}</span>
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
    hashiCorp: t('Đường dẫn của secret, rồi #tên-trường. Thêm ?version=2 để lấy bản cũ.'),
    aws: t(
      'Tên hoặc ARN, rồi #tên-trường nếu giá trị là JSON. ssm:/đường/dẫn cho Parameter Store.',
    ),
    onePassword: t('Địa chỉ op://… mà app 1Password cho chép bằng Copy Secret Reference.'),
    command: t('Chữ được đặt vào chỗ {place} của dòng lệnh.', { place: '{name}' }),
  })[kind];

/** Khi Vault không cho hỏi secret nằm ở đâu: người dùng nói rõ mount, loại và đường dẫn. */
function Mount({ place, onPlace }: { place: string; onPlace: (place: string) => void }) {
  // Tên trường được có dấu #.
  const [front = '', ...fields] = place.split('#');
  const field = fields.length ? `#${fields.join('#')}` : '';
  const [first = '', ...rest] = front.split('/');
  const [engine, setEngine] = useState<'kv2' | 'kv1' | 'raw'>('kv2');
  const [mount, setMount] = useState(first);
  const [path, setPath] = useState(rest.join('/'));
  const id = useId();
  const use = () => {
    const written = engine === 'raw' ? `raw:${path}` : `${engine}:${mount}:${path}`;
    onPlace(`${written}${field}`);
  };
  return (
    <div className={styles.mount}>
      <Field id={id} label={t('Loại')}>
        <Select
          id={id}
          label={t('Loại')}
          value={engine}
          options={[
            { value: 'kv2' as const, label: 'KV 2' },
            { value: 'kv1' as const, label: 'KV 1' },
            { value: 'raw' as const, label: t('Đọc thẳng (secret động)') },
          ]}
          onChange={setEngine}
        />
      </Field>
      {engine !== 'raw' && <TextField label="Mount" value={mount} onChange={setMount} mono />}
      <TextField label={t('Đường dẫn')} value={path} onChange={setPath} mono />
      <Button
        size="sm"
        disabled={!path.trim() || (engine !== 'raw' && !mount.trim())}
        onClick={use}
      >
        {t('Dùng chỗ này')}
      </Button>
    </div>
  );
}
