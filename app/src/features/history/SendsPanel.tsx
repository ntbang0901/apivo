import clsx from 'clsx';
import { History, MoreHorizontal, Pin } from 'lucide-react';
import { type KeyboardEvent, useEffect } from 'react';
import type { HistoryEntry } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { timeOf, useToday } from '../parts/days';
import { Waiting } from '../parts/Waiting';
import { removeSends } from './actions';
import { openFeed, readMore, refreshFeed, useFeeds } from './feeds';
import { HistoryOff, useIsRecording } from './HistoryOff';
import { worksFor } from './menu';
import { rowsOf } from './rows';
import { SendStatus, statusWords } from './SendStatus';
import styles from './SendsPanel.module.css';
import { showSendOrSay, stepSend } from './viewing';

const optionId = (id: number) => `sent-${id}`;

function menuFor(entry: HistoryEntry): MenuEntry[] {
  const { resend, save, keep, remove } = worksFor([entry]);
  return [resend, save, keep, '-', { ...remove, shortcut: 'Delete', danger: true }];
}

/** Khung phải: mọi lần gửi của request đang mở. Chọn một lần thì khung response hiện lần đó. */
export function SendsPanel({ tab: { id } }: { tab: TabData }) {
  const feed = useFeeds((feeds) => feeds[id]);
  const shown = useSends((state) => state.reports[id]?.history ?? null);
  const isOn = useIsRecording();
  const now = useToday();
  useEffect(() => void openFeed(id, { item: id }), [id]);
  useEffect(() => {
    if (shown !== null)
      document.getElementById(optionId(shown))?.scrollIntoView({ block: 'nearest' });
  }, [shown]);

  if (!feed) return null;
  if (feed.problem) {
    return (
      <EmptyState
        title={t('Chưa đọc được lịch sử')}
        actions={<Button onClick={() => void refreshFeed(id)}>{t('Thử lại')}</Button>}
      >
        <span className="selectable">{feed.problem}</span>
      </EmptyState>
    );
  }
  if (!feed.ready) return <Waiting />;
  if (!feed.entries.length) {
    return isOn ? (
      <EmptyState icon={History} title={t('Request này chưa được gửi lần nào')} />
    ) : (
      <HistoryOff />
    );
  }

  const press = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget || event.nativeEvent.isComposing) return;
    const keys: Record<string, () => unknown> = {
      ArrowDown: () => stepSend(id, 1),
      ArrowUp: () => stepSend(id, -1),
      Delete: () => shown !== null && removeSends([shown]),
      Backspace: () => (event.metaKey || event.ctrlKey) && shown !== null && removeSends([shown]),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
  return (
    <div
      role="listbox"
      tabIndex={0}
      aria-label={t('Các lần gửi của request này')}
      aria-activedescendant={shown === null ? undefined : optionId(shown)}
      className={styles.list}
      onKeyDown={press}
    >
      {rowsOf(feed.entries, now).map(({ key, title, entry }) =>
        entry ? (
          <Row
            key={key}
            entry={entry}
            isShown={entry.id === shown}
            onOpen={() => void showSendOrSay(id, entry.id)}
          />
        ) : (
          <div key={key} role="presentation" className={styles.day}>
            {title}
          </div>
        ),
      )}
      {feed.more && (
        <Button
          size="sm"
          variant="ghost"
          busy={feed.busy}
          className={styles.older}
          onClick={() => void readMore(id)}
        >
          {t('Tải thêm lần gửi cũ hơn')}
        </Button>
      )}
    </div>
  );
}

interface RowProps {
  entry: HistoryEntry;
  isShown: boolean;
  onOpen: () => void;
}

function Row({ entry, isShown, onOpen }: RowProps) {
  const time = timeOf(entry.at);
  const elapsed = entry.elapsed === null ? '' : formatMs(entry.elapsed);
  const size = entry.size === null ? '' : formatBytes(entry.size);
  const words = [time, statusWords(entry), elapsed, size, entry.kept && t('Đã ghim')];
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: danh sách giữ focus và báo dòng hiện tại bằng aria-activedescendant
    // biome-ignore lint/a11y/useKeyWithClickEvents: phím do danh sách nhận
    <div
      id={optionId(entry.id)}
      role="option"
      aria-label={words.filter(Boolean).join(', ')}
      aria-selected={isShown}
      className={clsx(styles.row, isShown && styles.shown)}
      onClick={onOpen}
    >
      <span className={styles.time}>{time}</span>
      <span className={styles.status}>
        <SendStatus entry={entry} />
      </span>
      <span className={styles.number}>{elapsed}</span>
      <span className={styles.number}>{size}</span>
      <span className={styles.pin}>{entry.kept && <Pin size={11} aria-hidden />}</span>
      <span className={styles.more}>
        <Menu align="end" items={() => menuFor(entry)}>
          <IconButton
            label={t('Việc khác với lần gửi lúc {time}', { time })}
            icon={MoreHorizontal}
            size="sm"
            tabIndex={-1}
            onClick={(event) => event.stopPropagation()}
          />
        </Menu>
      </span>
    </div>
  );
}
