import { Download, Plus, Trash2, Upload, Vault, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { useTabs } from '@/state/tabs';
import { readVault, useVault } from '@/state/vault';
import { useVaultSearch } from '@/state/vaultPage';
import { Button, IconButton } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { Waiting } from '../parts/Waiting';
import { removeItems } from './actions';
import { exportVault } from './ExportDialog';
import { GrantList } from './GrantList';
import { importVault } from './ImportDialog';
import { addItem } from './ItemDialog';
import { ItemTable } from './ItemTable';
import { LockBar } from './LockBar';
import { type Order, type Show, shownItems } from './rows';
import { StoreList } from './stores/StoreList';
import { useVaultUses } from './uses';
import styles from './VaultTab.module.css';
import { useVaultView } from './view';

export function VaultLabel() {
  return (
    <>
      <Vault size={14} aria-hidden />
      <span>{t('Két bí mật')}</span>
    </>
  );
}

/** Két dùng chung cho mọi workspace trên máy này. */
export function VaultTab() {
  const { state, items, problem } = useVault();
  const view = useVaultView(({ view }) => view);
  const isShown = useTabs(({ active }) => active?.type === 'vault');
  // Dùng một mục không làm két đổi, nên lần dùng cuối phải tự đọc lại khi quay về đây.
  useEffect(() => {
    if (isShown) void readVault();
  }, [isShown]);
  return (
    <div className={styles.tab}>
      <LockBar />
      {state && items ? (
        view === 'grants' ? (
          <GrantList />
        ) : view === 'stores' ? (
          <StoreList />
        ) : (
          <Items items={items} isShown={isShown} />
        )
      ) : problem ? (
        <EmptyState
          title={t('Chưa đọc được két')}
          actions={<Button onClick={() => void readVault()}>{t('Thử lại')}</Button>}
        >
          <span className="selectable">{problem}</span>
        </EmptyState>
      ) : (
        <Waiting />
      )}
    </div>
  );
}

const BY_NAME: Order = { by: 'name', down: false };

function Items({ items, isShown }: { items: VaultItemView[]; isShown: boolean }) {
  const query = useVaultSearch((search) => search.query);
  const [show, setShow] = useState<Show>('all');
  const [order, setOrder] = useMemory<Order>('vault order', BY_NAME, 'app');
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const uses = useVaultUses(isShown);
  const store = useVaultView((view) => view.store);
  const search = (query: string) => useVaultSearch.setState({ query });
  if (!items.length) return <Nothing />;

  const shown = shownItems(items, { query, show, order, store });
  const storeName = items.find((item) => item.store === store)?.storeName;
  // Mục đã bị lọc ra khỏi màn hình thì không được xóa hay xuất theo.
  const chosen = shown.filter(({ id }) => picked.has(id));
  const remove = async () => {
    if (await removeItems(chosen)) setPicked(new Set());
  };
  return (
    <>
      <div className={styles.toolbar}>
        <Button size="sm" variant="primary" icon={Plus} onClick={() => void addItem()}>
          {t('Thêm vào két')}
        </Button>
        <SearchField
          label={t('Tìm trong két')}
          value={query}
          onChange={search}
          className={styles.search}
        />
        <Segmented
          label={t('Lọc các mục')}
          value={show}
          options={[
            { value: 'all', label: t('Tất cả') },
            { value: 'empty', label: t('Chưa có giá trị') },
            { value: 'off', label: t('Đang tắt') },
            ...(items.some((item) => item.store !== null)
              ? [{ value: 'linked' as const, label: t('Từ kho ngoài') }]
              : []),
          ]}
          onChange={setShow}
        />
        {store !== null && (
          <Button size="sm" icon={X} onClick={() => useVaultView.setState({ store: null })}>
            {t('Chỉ kho “{name}”', { name: storeName ?? '' })}
          </Button>
        )}
        <span className={styles.space} />
        {chosen.length > 0 ? (
          <>
            <span className={styles.count}>{t('Đang chọn {count}', { count: chosen.length })}</span>
            <Button size="sm" icon={Download} onClick={() => void exportVault(chosen)}>
              {t('Xuất…')}
            </Button>
            <Button size="sm" icon={Trash2} onClick={() => void remove()}>
              {t('Xóa')}
            </Button>
            <IconButton
              label={t('Bỏ chọn')}
              icon={X}
              size="sm"
              onClick={() => setPicked(new Set())}
            />
          </>
        ) : (
          <>
            <Button size="sm" icon={Upload} onClick={() => void importVault()}>
              {t('Nhập…')}
            </Button>
            <Button size="sm" icon={Download} onClick={() => void exportVault()}>
              {t('Xuất…')}
            </Button>
          </>
        )}
      </div>
      {shown.length ? (
        <ItemTable
          items={shown}
          uses={uses}
          order={order}
          onOrder={setOrder}
          picked={picked}
          onPick={setPicked}
        />
      ) : (
        <EmptyState
          title={t('Không có mục nào khớp')}
          actions={
            <Button
              onClick={() => {
                search('');
                setShow('all');
                useVaultView.setState({ store: null });
              }}
            >
              {t('Hiện tất cả')}
            </Button>
          }
        />
      )}
    </>
  );
}

function Nothing() {
  return (
    <EmptyState
      icon={Vault}
      title={t('Két đang trống')}
      actions={
        <>
          <Button variant="primary" icon={Plus} onClick={() => void addItem()}>
            {t('Thêm vào két')}
          </Button>
          <Button icon={Upload} onClick={() => void importVault()}>
            {t('Nhập…')}
          </Button>
        </>
      }
    >
      {t(
        'Cất token, mật khẩu và khóa API ở đây rồi viết {place} trong request của bất cứ workspace nào. Giá trị được mã hóa trên máy này, không vào file, lịch sử hay console.',
        { place: '{{vault:tên}}' },
      )}
    </EmptyState>
  );
}
