import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowUp, MessagesSquare, X } from 'lucide-react';
import { type ReactNode, useId, useRef, useState } from 'react';
import type { MessageFilter } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { Button, IconButton } from '@/ui/Button';
import type { MenuEntry } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { type Chosen, MessageBar } from './MessageBar';
import { MessageDetail, seconds } from './MessageDetail';
import { plainTags, RowContent } from './MessageRow';
import styles from './Messages.module.css';
import { useCursor } from './useCursor';
import { ROW, useMessages } from './useMessages';

interface Props {
  /** The session name the message store records. */
  log: string;
  /** Labels to filter by. Empty means no label filter. */
  labels?: string[];
  /** Labels being hidden. */
  hidden?: string[];
  tags?: (tags: [string, string][]) => ReactNode;
  /** Extra items in the list menu. */
  more?: MenuEntry[];
}

/** A connection's messages: filter, search, read each, delete and save to a file. */
export function MessageList(props: Props) {
  return (
    <Safe place="danh sách tin" of={props.log}>
      <Messages key={props.log} {...props} />
    </Safe>
  );
}

function Messages({ log, labels, hidden, tags = plainTags, more = [] }: Props) {
  const [chosen, setChosen] = useState<Chosen>({ text: '', side: null, label: null });
  const box = useRef<HTMLDivElement>(null);
  const rowId = useId();
  const { text, side, label } = chosen;
  const filter: MessageFilter = {
    ...(side && { side }),
    ...(label !== null && { labels: [label] }),
    ...(hidden?.length && { hiddenLabels: hidden }),
    ...(text && { text }),
  };
  const isFiltered = Object.keys(filter).length > 0;
  const messages = useMessages(log, filter, box);
  const { data, count } = messages;
  const total = data?.total ?? 0;
  const found = data ? data.total - data.base : 0;

  const rows = useVirtualizer({
    count,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    getItemKey: (index) => total - 1 - index,
    overscan: 12,
  });

  const reveal = (position: number) => {
    const element = box.current;
    if (!element) return;
    const top = (total - 1 - position) * ROW;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + ROW > element.scrollTop + element.clientHeight) {
      element.scrollTop = top + ROW - element.clientHeight;
    }
    messages.onScroll();
  };

  const { cursor, second, current, compared, isGone, ...on } = useCursor({
    messages,
    era: JSON.stringify(filter),
    reveal,
  });
  const isOpen = !!cursor?.isOpen && !!current;
  return (
    <div className={styles.messages}>
      <div className={clsx(styles.split, isOpen && styles.open)}>
        <div className={styles.main}>
          <MessageBar
            log={log}
            labels={labels}
            filter={filter}
            chosen={chosen}
            onChoose={setChosen}
            found={found}
            more={more}
          />
          {messages.problem && (
            <Banner
              kind="error"
              actions={
                <Button size="sm" onClick={messages.retry}>
                  {t('Try again')}
                </Button>
              }
            >
              {messages.problem}
            </Banner>
          )}
          {!!data?.dropped && (
            <div className={styles.note}>
              {t('Dropped the {count} oldest messages to make room', {
                count: formatNumber(data.dropped),
              })}
            </div>
          )}
          {compared && current && (
            <div className={styles.note} role="status">
              <span>
                {t('{time} s between the two messages', {
                  time: seconds(Math.abs(compared.at - current.at)),
                })}
              </span>
              <IconButton
                label={t('Stop comparing times')}
                icon={X}
                size="sm"
                onClick={on.stopComparing}
              />
            </div>
          )}
          <div className={styles.frame}>
            {messages.newer > 0 && (
              <Button size="sm" icon={ArrowUp} className={styles.newer} onClick={messages.toTop}>
                {t('{count} new', { count: formatNumber(messages.newer) })}
              </Button>
            )}
            <div
              ref={box}
              role="listbox"
              tabIndex={0}
              aria-label={t('Messages')}
              aria-multiselectable={!!second}
              aria-activedescendant={cursor ? `${rowId}-${cursor.position}` : undefined}
              className={styles.list}
              onKeyDown={on.keyDown}
              onScroll={messages.onScroll}
            >
              <div
                role="presentation"
                className={styles.space}
                style={{ height: rows.getTotalSize() }}
              >
                {rows.getVirtualItems().map(({ index, start }) => {
                  const position = total - 1 - index;
                  const row = messages.at(position);
                  const isChosen = cursor?.position === position || second?.position === position;
                  return (
                    // biome-ignore lint/a11y/useKeyWithClickEvents: keys are handled by the whole list
                    <div
                      key={position}
                      id={`${rowId}-${position}`}
                      role="option"
                      tabIndex={-1}
                      aria-selected={isChosen}
                      className={clsx(styles.row, isChosen && styles.chosen)}
                      style={{ transform: `translateY(${start}px)` }}
                      onClick={(event) => row && on.click(position, row, event.shiftKey)}
                    >
                      {row && <RowContent row={row} tags={tags} />}
                      {data && position < data.base && (
                        <span className={styles.gone}>
                          {t('This message was dropped to make room')}
                        </span>
                      )}
                    </div>
                  );
                })}
              </div>
              {data && !count && (
                <EmptyState
                  icon={MessagesSquare}
                  title={isFiltered ? t('No matching messages') : t('No messages yet')}
                >
                  {isFiltered
                    ? t('Change the search or the filters to see the messages again.')
                    : t('Sent and received messages show up here, newest first.')}
                </EmptyState>
              )}
            </div>
          </div>
        </div>
        {isOpen && (
          <MessageDetail
            log={log}
            row={current}
            isGone={isGone}
            onClose={() => {
              on.close();
              box.current?.focus();
            }}
          />
        )}
      </div>
    </div>
  );
}
