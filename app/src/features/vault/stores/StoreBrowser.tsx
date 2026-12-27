import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowLeft, ChevronRight, Folder, KeyRound } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { KeystoreEntry, KeystoreView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { Waiting } from '../../parts/Waiting';
import { withStore } from './actions';
import styles from './stores.module.css';

/** Một chỗ đã đi qua, để quay lại. */
export interface Level {
  at: string;
  name: string;
}

/** Ở trong một secret của Vault, các dòng là trường của nó. */
export const isFields = (store: KeystoreView, at: string): boolean =>
  store.config.kind === 'hashiCorp' && at !== '' && !at.endsWith(':') && !at.endsWith('/');

interface Listing {
  entries: KeystoreEntry[];
  next: string | null;
}

/** Danh sách của một chỗ trong kho. `after` là xin thêm trang sau. */
function useListing(store: KeystoreView, at: string, query: string, round: number) {
  const [listing, setListing] = useState<Listing | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const current = useRef(0);
  const read = async (before: Listing | null) => {
    const mine = ++current.current;
    setBusy(true);
    setProblem(null);
    try {
      const page = await withStore(() =>
        call('keystore.browse', {
          id: store.id,
          at,
          query,
          ...(before?.next ? { after: before.next } : {}),
        }),
      );
      if (mine !== current.current) return;
      if (!page) setProblem(t('Cần đăng nhập mới xem được'));
      else setListing({ next: page.next, entries: [...(before?.entries ?? []), ...page.entries] });
    } catch (error) {
      if (mine === current.current) setProblem(errorMessage(error));
    } finally {
      if (mine === current.current) setBusy(false);
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: `read` đổi theo đúng những thứ này
  useEffect(() => {
    setListing(null);
    // AWS tìm ở phía server, nên chờ người dùng gõ xong.
    const timer = setTimeout(() => void read(null), query ? 300 : 0);
    return () => clearTimeout(timer);
  }, [store.id, at, query, round]);
  return { listing, problem, busy, more: () => void read(listing) };
}

interface Props {
  store: KeystoreView;
  path: Level[];
  onPath: (path: Level[]) => void;
  /** Chọn được nhiều: những chỗ đang được đánh dấu. */
  picked?: ReadonlyMap<string, string>;
  onPick: (entries: KeystoreEntry[], on: boolean) => void;
}

const ROW = 30;
const MANY = 200;

export function StoreBrowser({ store, path, onPath, picked, onPick }: Props) {
  const at = path.at(-1)?.at ?? '';
  const [query, setQuery] = useState('');
  const [round, setRound] = useState(0);
  const { listing, problem, busy, more } = useListing(store, at, query.trim(), round);
  const go = (next: Level[]) => {
    setQuery('');
    onPath(next);
  };
  const enter = (entry: KeystoreEntry) => {
    go([...path, { at: entry.place, name: entry.name }]);
  };
  // Chọn một chỗ của Vault thì còn phải vào trong để chọn trường. Chọn nhiều thì đánh dấu cả secret.
  const opens = (entry: KeystoreEntry) =>
    entry.folder || (!picked && store.config.kind === 'hashiCorp' && !isFields(store, at));
  const box = useRef<HTMLDivElement>(null);
  // Nút vừa bấm biến mất cùng danh sách cũ, nên phím phải được đưa vào danh sách mới.
  useEffect(() => {
    if (listing && document.activeElement?.matches('body, [data-dialog]')) {
      box.current?.querySelector<HTMLElement>('button, [role="checkbox"]')?.focus();
    }
  }, [listing]);
  const entries = listing?.entries ?? [];
  const free = picked ? entries.filter((entry) => !entry.folder && entry.linked === null) : [];
  const taken = free.filter((entry) => picked?.has(entry.place)).length;
  const isMany = entries.length > MANY;
  const list = useVirtualizer({
    count: isMany ? entries.length : 0,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const rows = list.getVirtualItems();
  const first = isMany ? (rows[0]?.index ?? 0) : 0;
  const end = isMany ? (rows.at(-1)?.index ?? -1) + 1 : entries.length;
  return (
    <div className={styles.browser}>
      <div className={styles.row}>
        <IconButton
          label={t('Quay lại')}
          icon={ArrowLeft}
          size="sm"
          disabled={!path.length}
          onClick={() => go(path.slice(0, -1))}
        />
        <span className={styles.crumbs} title={path.map(({ name }) => name).join(' ')}>
          {path.length ? path.map(({ name }) => name).join(' › ') : store.name}
        </span>
        <span className={styles.space} />
        <SearchField
          label={t('Tìm theo tên')}
          value={query}
          onChange={setQuery}
          // Enter ở ô tìm không được bấm nút chính của hộp.
          onKeyDown={(event) => event.key === 'Enter' && event.preventDefault()}
        />
      </div>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={() => setRound(round + 1)}>
              {t('Thử lại')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
      {free.length > 1 && (
        <Checkbox
          label={
            listing?.next
              ? t('Chọn cả {count} mục đã tải', { count: free.length })
              : t('Chọn cả {count} mục ở đây', { count: free.length })
          }
          checked={taken === free.length}
          indeterminate={taken > 0 && taken < free.length}
          onChange={(on) => onPick(free, on)}
        />
      )}
      <div ref={box} className={styles.entries}>
        {!listing && !problem && <Waiting />}
        {listing && entries.length === 0 && (
          <p className={styles.about}>
            {query
              ? t('Không có tên nào khớp')
              : !at && store.config.kind === 'hashiCorp'
                ? t(
                    'Token này không xem được danh sách KV nào. Vẫn gõ thẳng đường dẫn của secret vào mục được.',
                  )
                : t('Ở đây trống')}
          </p>
        )}
        <ul>
          {first > 0 && <li aria-hidden style={{ height: first * ROW }} />}
          {entries.slice(first, end).map((entry) => (
            <li key={entry.place} className={styles.entry}>
              {opens(entry) ? (
                <button type="button" className={styles.open} onClick={() => enter(entry)}>
                  {entry.folder ? (
                    <Folder size={14} aria-hidden />
                  ) : (
                    <KeyRound size={14} aria-hidden />
                  )}
                  <span className={styles.name} title={entry.name}>
                    {entry.name}
                  </span>
                  <ChevronRight size={14} aria-hidden />
                </button>
              ) : picked ? (
                entry.linked === null ? (
                  <Checkbox
                    label={entry.name}
                    checked={picked.has(entry.place)}
                    onChange={(on) => onPick([entry], on)}
                  />
                ) : (
                  <span className={styles.taken}>
                    {entry.name}
                    <span className={styles.about}>
                      {t('Đã có: {name}', { name: entry.linked })}
                    </span>
                  </span>
                )
              ) : (
                <button type="button" className={styles.open} onClick={() => onPick([entry], true)}>
                  <KeyRound size={14} aria-hidden />
                  <span className={styles.name} title={entry.name}>
                    {entry.name}
                  </span>
                </button>
              )}
            </li>
          ))}
          {end < entries.length && (
            <li aria-hidden style={{ height: (entries.length - end) * ROW }} />
          )}
        </ul>
        {listing?.next && (
          <Button size="sm" busy={busy} onClick={more}>
            {t('Tải thêm')}
          </Button>
        )}
      </div>
    </div>
  );
}
