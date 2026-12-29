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
      <span>{t('Vault')}</span>
    </>
  );
}

/** The vault is shared by every workspace on this machine. */
export function VaultTab() {
  const { state, items, problem } = useVault();
  const view = useVaultView(({ view }) => view);
  const isShown = useTabs(({ active }) => active?.type === 'vault');
  // Using an item does not change the vault, so last use is read again on returning here.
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
          title={t("Couldn't read the vault")}
          actions={<Button onClick={() => void readVault()}>{t('Try again')}</Button>}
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
  // Items filtered off screen must not be deleted or exported along.
  const chosen = shown.filter(({ id }) => picked.has(id));
  const remove = async () => {
    if (await removeItems(chosen)) setPicked(new Set());
  };
  return (
    <>
      <div className={styles.toolbar}>
        <Button size="sm" variant="primary" icon={Plus} onClick={() => void addItem()}>
          {t('Add to the vault')}
        </Button>
        <SearchField
          label={t('Search the vault')}
          value={query}
          onChange={search}
          className={styles.search}
        />
        <Segmented
          label={t('Filter items')}
          value={show}
          options={[
            { value: 'all', label: t('All') },
            { value: 'empty', label: t('No value yet') },
            { value: 'off', label: t('Off') },
            ...(items.some((item) => item.store !== null)
              ? [{ value: 'linked' as const, label: t('From external stores') }]
              : []),
          ]}
          onChange={setShow}
        />
        {store !== null && (
          <Button size="sm" icon={X} onClick={() => useVaultView.setState({ store: null })}>
            {t('Store “{name}” only', { name: storeName ?? '' })}
          </Button>
        )}
        <span className={styles.space} />
        {chosen.length > 0 ? (
          <>
            <span className={styles.count}>{t('{count} selected', { count: chosen.length })}</span>
            <Button size="sm" icon={Download} onClick={() => void exportVault(chosen)}>
              {t('Export…')}
            </Button>
            <Button size="sm" icon={Trash2} onClick={() => void remove()}>
              {t('Delete')}
            </Button>
            <IconButton
              label={t('Clear selection')}
              icon={X}
              size="sm"
              onClick={() => setPicked(new Set())}
            />
          </>
        ) : (
          <>
            <Button size="sm" icon={Upload} onClick={() => void importVault()}>
              {t('Import…')}
            </Button>
            <Button size="sm" icon={Download} onClick={() => void exportVault()}>
              {t('Export…')}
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
          title={t('No matching items')}
          actions={
            <Button
              onClick={() => {
                search('');
                setShow('all');
                useVaultView.setState({ store: null });
              }}
            >
              {t('Show all')}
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
      title={t('The vault is empty')}
      actions={
        <>
          <Button variant="primary" icon={Plus} onClick={() => void addItem()}>
            {t('Add to the vault')}
          </Button>
          <Button icon={Upload} onClick={() => void importVault()}>
            {t('Import…')}
          </Button>
        </>
      }
    >
      {t(
        'Keep tokens, passwords and API keys here, then write {place} in a request in any workspace. Values are encrypted on this machine and never go into files, history or the console.',
        { place: '{{vault:name}}' },
      )}
    </EmptyState>
  );
}
