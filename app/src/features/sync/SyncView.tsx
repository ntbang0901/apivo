import { CloudUpload, Ellipsis, Pause, Play, RefreshCw, Unplug } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { HeldItem, LogEntry, QuestionView, SyncState } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { partName } from '@/shell/partNames';
import { runCommand } from '@/shell/registry';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { openSettings } from '@/state/settingsPage';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { disconnect, setPaused, syncNow } from './actions';
import { openConnect, openSignIn } from './ConnectDialog';
import { openQuestions } from './QuestionDialog';
import { openRemovals } from './RemovalDialog';
import { isLinked, refresh, useSync } from './state';
import styles from './sync.module.css';
import { statusOf } from './words';

/** Mục Đồng bộ trong thanh bên. */
export function SyncView() {
  const state = useSync((sync) => sync.state);
  useEffect(() => void refresh(), []);
  const actions = isLinked(state) ? <LinkedMenu state={state} /> : undefined;
  return (
    <SidebarFrame title={t('Đồng bộ')} actions={actions}>
      {state?.phase === 'off' && (
        <EmptyState
          icon={CloudUpload}
          title={t('Chưa nối với server nào')}
          actions={
            <Button variant="primary" onClick={() => void openConnect()}>
              {t('Đồng bộ với server…')}
            </Button>
          }
        >
          {t(
            'Nối workspace với một server s1post để làm chung với cả nhóm, hoặc tải một workspace của nhóm về máy.',
          )}
        </EmptyState>
      )}
      {isLinked(state) && <Linked state={state} />}
    </SidebarFrame>
  );
}

function LinkedMenu({ state }: { state: SyncState }) {
  return (
    <Menu
      items={[
        state.phase === 'paused'
          ? { label: t('Đồng bộ tiếp'), icon: Play, onSelect: () => void setPaused(false) }
          : { label: t('Tạm dừng đồng bộ'), icon: Pause, onSelect: () => void setPaused(true) },
        { label: t('Danh sách server'), onSelect: () => openSettings('server') },
        '-',
        {
          label: t('Bỏ nối workspace…'),
          icon: Unplug,
          danger: true,
          onSelect: () => void disconnect(),
        },
      ]}
    >
      <IconButton label={t('Việc khác với đồng bộ')} icon={Ellipsis} size="sm" />
    </Menu>
  );
}

function Linked({ state }: { state: SyncState }) {
  const { icon: Icon, text, alert, spinning } = statusOf(state);
  return (
    <div className={styles.panel}>
      <div className={styles.summary}>
        <Icon
          size={16}
          aria-hidden
          className={spinning ? styles.spin : alert ? styles.alert : ''}
        />
        <div className={styles.words}>
          <strong role="status">{text}</strong>
          {state.server && (
            <span className={styles.dim}>
              {t('{name} trên {server}', {
                name: state.account ?? '',
                server: state.server.name,
              })}
            </span>
          )}
        </div>
      </div>
      <div className={styles.buttons}>
        <Button
          size="sm"
          variant="primary"
          icon={RefreshCw}
          busy={state.phase === 'working'}
          onClick={() => void syncNow()}
        >
          {t('Đồng bộ ngay')}
        </Button>
        {state.phase === 'paused' && (
          <Button size="sm" icon={Play} onClick={() => void setPaused(false)}>
            {t('Đồng bộ tiếp')}
          </Button>
        )}
      </div>
      <Trouble state={state} />
      <Mode state={state} />
      <Questions state={state} />
      <Held state={state} />
      <Activity state={state} />
    </div>
  );
}

function Trouble({ state }: { state: SyncState }) {
  const { phase, why, message, server, account, branch } = state;
  const signIn = async () => {
    const found = (await call('remote.list')).find(({ id }) => id === server?.id);
    if (found) await openSignIn({ address: found.address, pin: found.pin, login: account ?? '' });
  };
  return (
    <>
      {phase === 'signedOut' && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void signIn()}>
              {t('Đăng nhập lại')}
            </Button>
          }
        >
          {t('Phiên đăng nhập không còn dùng được. Mọi thứ ở máy này còn nguyên.')}
        </Banner>
      )}
      {why === 'removals' && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" variant="primary" onClick={() => void openRemovals()}>
              {t('Xem và chọn')}
            </Button>
          }
        >
          {t('{count} mục biến mất mà app không xóa. Đồng bộ dừng chờ bạn.', {
            count: state.removals.length,
          })}
        </Banner>
      )}
      {why === 'gone' && (
        <Banner kind="error">
          {t(
            'Workspace này không còn trên server, hoặc bạn không còn được xem. File ở máy giữ nguyên.',
          )}
        </Banner>
      )}
      {(why === 'failed' || (phase === 'offline' && message)) && (
        <Banner kind={why === 'failed' ? 'error' : 'info'}>{sentenceCase(message ?? '')}</Banner>
      )}
      {branch && (
        <Banner kind="warn">
          {t(
            'Đang ở nhánh {now}, lần đồng bộ trước ở nhánh {before}. Đồng bộ lúc này sẽ gửi khác biệt giữa hai nhánh cho cả nhóm.',
            { now: branch.current, before: branch.previous },
          )}
        </Banner>
      )}
    </>
  );
}

const sentenceCase = (text: string) => text.replace(/^./, (first) => first.toUpperCase());

function Mode({ state }: { state: SyncState }) {
  const change = async (mode: SyncState['mode']) => {
    const next = await attempt(t('Chưa đổi được'), () => call('sync.setMode', { mode }));
    if (next) useSync.setState({ state: next });
  };
  return (
    <div className={styles.mode}>
      <Segmented
        label={t('Khi nào đồng bộ')}
        value={state.mode}
        options={[
          { value: 'auto', label: t('Tự đồng bộ') },
          { value: 'manual', label: t('Khi tôi bấm') },
        ]}
        onChange={(mode) => void change(mode)}
      />
      {state.git && state.mode === 'manual' && (
        <span className={styles.dim}>{t('Workspace là repo Git nên app không tự gửi.')}</span>
      )}
    </div>
  );
}

/** Đọc lại khi có gì của đồng bộ đổi. */
function useListed<T>(state: SyncState, read: () => Promise<T[]>): T[] {
  const [list, setList] = useState<T[]>([]);
  const { syncedAt, questions, held, phase } = state;
  // biome-ignore lint/correctness/useExhaustiveDependencies: bốn giá trị này chỉ để biết lúc đọc lại
  useEffect(() => {
    let stale = false;
    read()
      .then((found) => !stale && setList(found))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [syncedAt, questions, held, phase]);
  return list;
}

function Section({ title, children }: { title: string; children: React.ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <h3 className={styles.heading}>{title}</h3>
      {children}
    </section>
  );
}

const readQuestions = () => call('sync.questions', { reveal: false });

function Questions({ state }: { state: SyncState }) {
  const list = useListed<QuestionView>(state, readQuestions);
  if (!state.questions || !list.length) return null;
  return (
    <Section title={t('Cần chọn')}>
      <ul className={styles.list}>
        {list.map(({ id, item, name, fields, by, at }) => (
          <li key={id}>
            <button type="button" className={styles.row} onClick={() => void openQuestions(item)}>
              <span className={styles.name}>{namedOr(name)}</span>
              <span className={styles.dim}>
                {[fields.map(partName).join(', '), by, formatAgo(at)].filter(Boolean).join(' · ')}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}

const REASONS: Record<HeldItem['reason'], () => string> = {
  broken: () => t('File đang hỏng, sửa xong sẽ ghép'),
  newer: () => t('Cần cập nhật app để thấy'),
  notTaken: () => t('Không có chỗ đặt trong workspace'),
  denied: () => t('Bạn không có quyền sửa nên thay đổi ở lại máy này'),
  invalid: () => t('Server không nhận: quá lớn hoặc có giá trị bí mật'),
};

const readHeld = () => call('sync.held');

function Held({ state }: { state: SyncState }) {
  const list = useListed<HeldItem>(state, readHeld);
  if (!state.held || !list.length) return null;
  return (
    <Section title={t('Đang chờ')}>
      <ul className={styles.list}>
        {list.map(({ id, name, reason }) => (
          <li key={`${id}-${reason}`}>
            <Entry item={id} title={namedOr(name)} detail={REASONS[reason]()} />
          </li>
        ))}
      </ul>
    </Section>
  );
}

function Entry({ item, title, detail }: { item: string; title: string; detail: string }) {
  const content = (
    <>
      <span className={styles.name}>{title}</span>
      <span className={styles.dim}>{detail}</span>
    </>
  );
  if (!nodeOf(item)) return <div className={styles.row}>{content}</div>;
  return (
    <button type="button" className={styles.row} onClick={() => openItem(item)}>
      {content}
    </button>
  );
}

function lineOf({ what, name }: LogEntry): string {
  const named = { name: namedOr(name) };
  const count = Number(name);
  const lines: Record<string, () => string> = {
    added: () => t('Nhận thêm {name}', named),
    updated: () => t('{name} được sửa', named),
    moved: () => t('{name} đổi chỗ', named),
    removed: () => t('{name} bị xóa', named),
    unseen: () => t('Không còn được xem {name}', named),
    restored: () => t('Đưa về lại {name}', named),
    sent: () => t('Gửi {count} thay đổi', { count }),
    revived: () => t('Đưa về lại {count} mục vì bên kia còn cần', { count }),
    placeLost: () => t('{count} lần chuyển chỗ theo bản trên server', { count }),
  };
  return lines[what]?.() ?? name;
}

const readLog = () => call('sync.log', {});

function Activity({ state }: { state: SyncState }) {
  const list = useListed<LogEntry>(state, readLog);
  if (!list.length) return null;
  const hasTrash = list.some(({ what }) => what === 'removed' || what === 'unseen');
  return (
    <Section title={t('Vừa rồi')}>
      <ul className={styles.list}>
        {list.slice(0, 40).map((entry) => (
          <li
            key={entry.id}
            title={formatDate(entry.at, { dateStyle: 'medium', timeStyle: 'short' })}
          >
            <Entry
              item={entry.item}
              title={lineOf(entry)}
              detail={[entry.by, formatAgo(entry.at)].filter(Boolean).join(' · ')}
            />
          </li>
        ))}
      </ul>
      {hasTrash && (
        <Button size="sm" variant="ghost" onClick={() => runCommand('trash.open')}>
          {t('Xem thứ đã xóa trong thùng rác')}
        </Button>
      )}
    </Section>
  );
}
