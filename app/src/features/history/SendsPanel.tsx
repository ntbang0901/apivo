import clsx from 'clsx';
import { History, MoreHorizontal, Pin } from 'lucide-react';
import { type KeyboardEvent, useEffect } from 'react';
import type { HistoryEntry } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useSidebar } from '@/shell/areas';
import { sendMenu } from '@/shell/registry';
import { useSends } from '@/state/send';
import type { TabData } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { timeOf, useToday } from '../parts/days';
import { Waiting } from '../parts/Waiting';
import { removeSendOf } from './actions';
import { openFeed, readMore, refreshFeed, useFeeds } from './feeds';
import { HistoryOff, useIsRecording } from './HistoryOff';
import { LoadProblem } from './LoadProblem';
import { worksFor } from './menu';
import { useOwner } from './owners';
import { rowsOf } from './rows';
import { ResendingBar } from './SelectionBar';
import { SendStatus, statusWords } from './SendStatus';
import styles from './SendsPanel.module.css';
import { showSendOrSay, stepSend } from './viewing';

const optionId = (id: number) => `sent-${id}`;

function menuFor(id: string, entry: HistoryEntry): MenuEntry[] {
  const { resend, save, keep, remove } = worksFor([entry]);
  const onSelect = () => void removeSendOf(id, entry.id);
  return [
    resend,
    ...sendMenu([entry]),
    save,
    keep,
    '-',
    { ...remove, onSelect, shortcut: 'Delete', danger: true },
  ];
}

/** The side panel: every send of the open request. Choosing one shows it in the response pane. */
export function SendsPanel({ tab: { id } }: { tab: TabData }) {
  const owner = useOwner(id);
  const feed = useFeeds((feeds) => feeds[owner]);
  const shown = useSends((state) => state.reports[id]?.history ?? null);
  const isOn = useIsRecording();
  const now = useToday();
  const [sidebar] = useSidebar();
  useEffect(() => void openFeed(owner, { item: owner }), [owner]);
  useEffect(() => {
    if (shown !== null)
      document.getElementById(optionId(shown))?.scrollIntoView({ block: 'nearest' });
  }, [shown]);

  if (!feed) return null;
  if (feed.problem && !feed.ready) {
    return (
      <EmptyState
        title={t("Couldn't read the history")}
        actions={<Button onClick={() => void refreshFeed(owner)}>{t('Try again')}</Button>}
      >
        <span className="selectable">{feed.problem}</span>
      </EmptyState>
    );
  }
  if (!feed.ready) return <Waiting />;
  if (!feed.entries.length) {
    return isOn ? (
      <EmptyState icon={History} title={t("This request hasn't been sent yet")} />
    ) : (
      <HistoryOff />
    );
  }

  const press = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget || event.nativeEvent.isComposing) return;
    const keys: Record<string, () => unknown> = {
      ArrowDown: () => stepSend(id, 1),
      ArrowUp: () => stepSend(id, -1),
      Delete: () => shown !== null && removeSendOf(id, shown),
      Backspace: () =>
        (event.metaKey || event.ctrlKey) && shown !== null && removeSendOf(id, shown),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
  return (
    <>
      <div
        role="listbox"
        tabIndex={0}
        aria-label={t("This request's sends")}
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
              menu={() => menuFor(id, entry)}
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
            onClick={() => void readMore(owner)}
          >
            {t('Load older sends')}
          </Button>
        )}
      </div>
      {feed.problem && <LoadProblem feed={owner} problem={feed.problem} />}
      {/* The History section, when open, already has this row. */}
      {sidebar !== 'history' && <ResendingBar />}
    </>
  );
}

interface RowProps {
  entry: HistoryEntry;
  isShown: boolean;
  menu: () => MenuEntry[];
  onOpen: () => void;
}

function Row({ entry, isShown, menu, onOpen }: RowProps) {
  const time = timeOf(entry.at);
  const elapsed = entry.elapsed === null ? '' : formatMs(entry.elapsed);
  const size = entry.size === null ? '' : formatBytes(entry.size);
  const words = [time, statusWords(entry), elapsed, size, entry.kept && t('Pinned')];
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
    // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled by the list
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
      <span className={clsx(styles.number, styles.size)}>{size}</span>
      <span className={styles.pin}>{entry.kept && <Pin size={11} aria-hidden />}</span>
      <span className={styles.more}>
        <Menu align="end" items={menu}>
          <IconButton
            label={t('More actions for the send at {time}', { time })}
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
