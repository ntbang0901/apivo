import clsx from 'clsx';
import {
  Ellipsis,
  KeyRound,
  ListPlus,
  LogIn,
  LogOut,
  Pencil,
  Plus,
  Radio,
  RotateCcw,
  Trash2,
  Vault,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import type { KeystoreReach, KeystoreView } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { needsSignIn, readKeystores, useKeystoreList, useKeystores } from '@/state/keystore';
import { useVaultSearch } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { Waiting } from '../../parts/Waiting';
import { useVaultView } from '../view';
import { checkStore, forgetValues, removeStore, signOut } from './actions';
import { addMany } from './BulkDialog';
import { kindName } from './draft';
import { addStore, editStore } from './StoreDialog';
import { signIn } from './signIn';
import styles from './stores.module.css';
import { stateLook, whereOf } from './summary';

export function StoreList() {
  const list = useKeystoreList();
  const problem = useKeystores((stores) => stores.problem);
  if (!list) {
    return problem ? (
      <EmptyState
        title={t('Chưa đọc được danh sách kho')}
        actions={<Button onClick={() => void readKeystores()}>{t('Thử lại')}</Button>}
      >
        <span className="selectable">{problem}</span>
      </EmptyState>
    ) : (
      <Waiting />
    );
  }
  if (!list.length) {
    return (
      <>
        <Unreadable />
        <Nothing />
      </>
    );
  }
  return (
    <>
      <Unreadable />
      <div className={styles.toolbar}>
        <Button size="sm" variant="primary" icon={Plus} onClick={() => void addStore()}>
          {t('Nối kho')}
        </Button>
        <span className={styles.space} />
        <Button size="sm" icon={RotateCcw} onClick={() => void forgetValues()}>
          {t('Lấy lại mọi giá trị')}
        </Button>
      </div>
      <ul className={styles.list} aria-label={t('Các kho bí mật ngoài')}>
        {list.map((store) => (
          <Store key={store.id} store={store} />
        ))}
      </ul>
    </>
  );
}

/** Dữ liệu dùng chung với một bản app mới hơn. */
function Unreadable() {
  const names = useKeystores((stores) => stores.unreadable);
  if (!names.length) return null;
  return (
    <Banner kind="warn">
      {t('Bản app này không đọc được {names}. Cập nhật app để dùng.', { names: names.join(', ') })}
    </Banner>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={Vault}
      title={t('Chưa nối kho nào')}
      actions={
        <Button variant="primary" icon={Plus} onClick={() => void addStore()}>
          {t('Nối kho')}
        </Button>
      }
    >
      {t(
        'Nối HashiCorp Vault, AWS, 1Password hay một lệnh trên máy. Request vẫn viết {place}, còn giá trị được lấy từ kho lúc gửi và không nằm lại trên máy.',
        { place: '{{vault:tên}}' },
      )}
    </EmptyState>
  );
}

function showItems(store: KeystoreView): void {
  useVaultSearch.setState({ query: '' });
  useVaultView.setState({ view: 'items', store: store.id });
}

function Store({ store }: { store: KeystoreView }) {
  const [reach, setReach] = useState<KeystoreReach | null>(null);
  const [busy, setBusy] = useState(false);
  const { name, config, state, step, signedIn, items } = store;
  const { icon: Icon, tone, text } = stateLook(state);
  const shape = JSON.stringify(config);
  // biome-ignore lint/correctness/useExhaustiveDependencies: sửa kết nối rồi thì kết quả cũ không còn đúng
  useEffect(() => setReach(null), [shape]);
  const replace =
    step === 'token' ? t('Thay token…') : step === 'secretId' ? t('Thay Secret ID…') : null;
  const isMissing = state.type === 'noCredentials' && replace === null;
  const isTokenFile =
    config.kind === 'hashiCorp' && config.auth.method === 'token' && config.auth.fromFile;
  const check = async () => {
    setBusy(true);
    setReach(await checkStore(store));
    setBusy(false);
  };
  const enter = async () => {
    if (await signIn(store.id)) await check();
  };
  const more = (): MenuEntry[] => [
    { label: t('Lấy giá trị mới'), icon: RotateCcw, onSelect: () => void forgetValues(store) },
    replace !== null && { label: replace, icon: KeyRound, onSelect: () => void enter() },
    signedIn && { label: t('Đăng xuất'), icon: LogOut, onSelect: () => void signOut(store) },
    { label: t('Sửa…'), icon: Pencil, onSelect: () => void editStore(store) },
    '-',
    { label: t('Xóa'), icon: Trash2, danger: true, onSelect: () => void removeStore(store) },
  ];
  return (
    <li className={styles.store} data-store={name}>
      <div className={styles.head}>
        <div className={styles.words}>
          <div className={styles.title}>
            <span className={styles.name} title={name}>
              {name}
            </span>
            <span className={styles.badge}>{kindName(config.kind)}</span>
          </div>
          <div className={clsx(styles.where, 'mono')} title={whereOf(config)}>
            {whereOf(config)}
          </div>
        </div>
        <span className={clsx(styles.state, styles[tone])}>
          <Icon size={14} aria-hidden />
          {text}
        </span>
      </div>
      {state.type === 'failed' ? (
        <p className={clsx(styles.reason, 'selectable')}>{sentence(state.reason)}</p>
      ) : isMissing && isTokenFile ? (
        <p className={styles.about}>
          {t('Chạy {command} trong terminal rồi bấm Kiểm tra.', { command: 'vault login' })}
        </p>
      ) : (
        !isMissing &&
        reach?.signedIn === (state.type === 'ready') && (
          <p className={clsx(styles.about, 'selectable')}>{reach.detail}</p>
        )
      )}
      <div className={styles.actions}>
        {needsSignIn(store) && (
          <Button size="sm" variant="primary" icon={LogIn} onClick={() => void enter()}>
            {t('Đăng nhập')}
          </Button>
        )}
        {replace !== null && state.type === 'failed' && (
          <Button size="sm" icon={KeyRound} onClick={() => void enter()}>
            {replace}
          </Button>
        )}
        {isMissing && !isTokenFile && (
          <Button size="sm" variant="primary" icon={KeyRound} onClick={() => void editStore(store)}>
            {t('Điền khóa…')}
          </Button>
        )}
        <Button size="sm" icon={Radio} busy={busy} onClick={() => void check()}>
          {t('Kiểm tra§kho')}
        </Button>
        {config.kind !== 'command' && (
          <Button size="sm" icon={ListPlus} onClick={() => void addMany(store)}>
            {t('Thêm mục từ kho…')}
          </Button>
        )}
        <span className={styles.space} />
        {items > 0 ? (
          <Button size="sm" variant="ghost" onClick={() => showItems(store)}>
            {t('{count} mục đang dùng', { count: items })}
          </Button>
        ) : (
          <span className={styles.about}>{t('Chưa mục nào dùng')}</span>
        )}
        <Menu align="end" items={more}>
          <IconButton label={t('Việc khác với {name}', { name })} icon={Ellipsis} size="sm" />
        </Menu>
      </div>
    </li>
  );
}
