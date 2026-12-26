import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ArrowUp, MessagesSquare, X } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useId, useRef, useState } from 'react';
import type { MessageFilter, MessageRow } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { Button, IconButton } from '@/ui/Button';
import type { MenuEntry } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { type Chosen, MessageBar } from './MessageBar';
import { MessageDetail, seconds } from './MessageDetail';
import { plainTags, RowContent } from './MessageRow';
import styles from './Messages.module.css';
import { ROW, useMessages } from './useMessages';

interface Props {
  /** Tên phiên mà kho tin được ghi. */
  log: string;
  /** Những nhãn để lọc. Trống thì không có ô lọc theo nhãn. */
  labels?: string[];
  /** Những nhãn đang được giấu. */
  hidden?: string[];
  tags?: (tags: [string, string][]) => ReactNode;
  /** Việc thêm trong menu của danh sách. */
  more?: MenuEntry[];
}

/** Dòng đang được chỉ tới, tính theo vị trí để tin mới không làm nó đổi. */
interface Cursor {
  position: number;
  row: MessageRow | null;
  isOpen: boolean;
}

/** Tin nhắn của một kết nối: lọc, tìm, đọc từng tin, xóa và lưu ra file. */
export function MessageList(props: Props) {
  return (
    <Safe place="danh sách tin" of={props.log}>
      <Messages key={props.log} {...props} />
    </Safe>
  );
}

function Messages({ log, labels, hidden, tags = plainTags, more = [] }: Props) {
  const [chosen, setChosen] = useState<Chosen>({ text: '', side: null, label: null });
  const [cursor, setCursor] = useState<Cursor | null>(null);
  const [second, setSecond] = useState<Pick<Cursor, 'position' | 'row'> | null>(null);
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

  // Đổi bộ lọc hay vừa xóa thì vị trí cũ chỉ vào tin khác.
  const era = JSON.stringify(filter);
  const [before, setBefore] = useState({ era, total });
  if (before.era !== era || before.total !== total) {
    setBefore({ era, total });
    if (before.era !== era || total < before.total) {
      setCursor(null);
      setSecond(null);
    }
  }

  const loaded = cursor && messages.at(cursor.position);
  if (cursor && loaded && loaded !== cursor.row) {
    // Xóa rồi đưa lại thì vị trí cũ thành chỗ của tin khác, mà tổng số tin không hề giảm.
    const isSame = !cursor.row || cursor.row.seq === loaded.seq;
    setCursor(isSame ? { ...cursor, row: loaded } : null);
    if (!isSame) setSecond(null);
  }
  const current = loaded ?? cursor?.row ?? null;
  const compared = second && (messages.at(second.position) ?? second.row);
  const isGone = !!cursor && !!data && cursor.position < data.base;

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

  const moveTo = (position: number, isComparing = false) => {
    if (!data || !count) return;
    const next = Math.max(data.base, Math.min(total - 1, position));
    const row = messages.at(next) ?? null;
    if (cursor && isComparing) {
      setSecond(next === cursor.position ? null : { position: next, row });
    } else {
      setCursor({ position: next, row, isOpen: !!cursor?.isOpen });
      setSecond(null);
    }
    reveal(next);
  };

  const keyDown = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    if (event.key === 'Escape' && cursor?.isOpen) {
      event.stopPropagation();
      setCursor({ ...cursor, isOpen: false });
      return;
    }
    if (event.key === 'Enter' && cursor) {
      event.preventDefault();
      setCursor({ ...cursor, isOpen: !cursor.isOpen });
      return;
    }
    const step = { ArrowDown: -1, ArrowUp: 1, PageDown: -10, PageUp: 10 }[event.key];
    const end = { Home: total - 1, End: data?.base ?? 0 }[event.key];
    if (step === undefined && end === undefined) return;
    event.preventDefault();
    const from = (event.shiftKey && second) || cursor;
    // Chưa chỉ vào đâu thì mũi tên đầu tiên chọn tin mới nhất.
    moveTo(end ?? (from ? from.position + (step ?? 0) : total - 1), event.shiftKey);
  };

  const click = (position: number, row: MessageRow, isShift: boolean) => {
    if (isShift && current) {
      setSecond({ position, row });
      return;
    }
    const isSame = cursor?.position === position && cursor.isOpen;
    setCursor({ position, row, isOpen: !isSame });
    setSecond(null);
  };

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
                  {t('Thử lại')}
                </Button>
              }
            >
              {messages.problem}
            </Banner>
          )}
          {!!data?.dropped && (
            <div className={styles.note}>
              {t('Đã bỏ {count} tin cũ nhất để nhường chỗ', {
                count: formatNumber(data.dropped),
              })}
            </div>
          )}
          {compared && current && (
            <div className={styles.note} role="status">
              <span>
                {t('Hai tin cách nhau {time} giây', {
                  time: seconds(Math.abs(compared.at - current.at)),
                })}
              </span>
              <IconButton
                label={t('Thôi so giờ')}
                icon={X}
                size="sm"
                onClick={() => setSecond(null)}
              />
            </div>
          )}
          <div className={styles.frame}>
            {messages.newer > 0 && (
              <Button size="sm" icon={ArrowUp} className={styles.newer} onClick={messages.toTop}>
                {t('{count} tin mới', { count: formatNumber(messages.newer) })}
              </Button>
            )}
            <div
              ref={box}
              role="listbox"
              tabIndex={0}
              aria-label={t('Các tin')}
              aria-multiselectable={!!second}
              aria-activedescendant={cursor ? `${rowId}-${cursor.position}` : undefined}
              className={styles.list}
              onKeyDown={keyDown}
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
                    // biome-ignore lint/a11y/useKeyWithClickEvents: phím do cả danh sách nhận
                    <div
                      key={position}
                      id={`${rowId}-${position}`}
                      role="option"
                      tabIndex={-1}
                      aria-selected={isChosen}
                      className={clsx(styles.row, isChosen && styles.chosen)}
                      style={{ transform: `translateY(${start}px)` }}
                      onClick={(event) => row && click(position, row, event.shiftKey)}
                    >
                      {row && <RowContent row={row} tags={tags} />}
                      {data && position < data.base && (
                        <span className={styles.gone}>{t('Tin này đã bị bỏ để nhường chỗ')}</span>
                      )}
                    </div>
                  );
                })}
              </div>
              {data && !count && (
                <EmptyState
                  icon={MessagesSquare}
                  title={isFiltered ? t('Không có tin nào khớp') : t('Chưa có tin nào')}
                >
                  {isFiltered
                    ? t('Đổi chữ cần tìm hoặc bộ lọc để thấy lại các tin.')
                    : t('Tin gửi và tin nhận hiện ở đây, mới nhất ở trên.')}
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
              if (cursor) setCursor({ ...cursor, isOpen: false });
              box.current?.focus();
            }}
          />
        )}
      </div>
    </div>
  );
}
