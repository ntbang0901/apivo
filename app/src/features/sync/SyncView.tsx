import { CloudUpload, Ellipsis, Pause, Play, RefreshCw, Unplug } from 'lucide-react';
import { useEffect } from 'react';
import type { HeldItem, LinkState, QuestionView } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { openSettings } from '@/state/settingsPage';
import { Button, IconButton } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { Activity } from './Activity';
import { disconnect, setPaused, syncNow } from './actions';
import { openConnect, openSignIn } from './ConnectDialog';
import { Entry, Section, useListed } from './parts';
import { openQuestions } from './QuestionDialog';
import { openRemovals } from './RemovalDialog';
import { isLinked, refresh, useSync } from './state';
import styles from './sync.module.css';
import { fieldName, statusOf } from './words';

/** Mục Đồng bộ trong thanh bên. */
export function SyncView() {
  const { state, problem } = useSync();
  useEffect(() => void refresh(), []);
  const actions = isLinked(state) ? <LinkedMenu state={state} /> : undefined;
  return (
    <SidebarFrame title={t('Đồng bộ')} actions={actions}>
      {problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={() => void refresh()}>
              {t('Thử lại')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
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
            'Nối workspace với một server {app} để làm chung với cả nhóm, hoặc tải một workspace của nhóm về máy.',
          )}
        </EmptyState>
      )}
      {isLinked(state) && <Linked state={state} />}
    </SidebarFrame>
  );
}

function LinkedMenu({ state }: { state: LinkState }) {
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

function Linked({ state }: { state: LinkState }) {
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

function Trouble({ state }: { state: LinkState }) {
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

function Mode({ state }: { state: LinkState }) {
  const change = async (mode: LinkState['mode']) => {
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

const readQuestions = () => call('sync.questions', { reveal: false });

function Questions({ state }: { state: LinkState }) {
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
                {[fields.map(fieldName).join(', '), by, formatAgo(at)].filter(Boolean).join(' · ')}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </Section>
  );
}

const REASONS: Record<HeldItem['reason'], () => string> = {
  broken: () => t('File đang hỏng, sửa xong sẽ tự đồng bộ'),
  newer: () => t('Cần cập nhật app để thấy'),
  notTaken: () => t('Không có chỗ đặt trong workspace'),
  denied: () => t('Bạn không có quyền sửa nên thay đổi ở lại máy này'),
  invalid: () => t('Server không nhận: quá lớn hoặc có giá trị bí mật'),
};

const readHeld = () => call('sync.held');

function Held({ state }: { state: LinkState }) {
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
