import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowDown } from 'lucide-react';
import { type MouseEvent, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { offerKey, useTurnOffers } from '@/features/parts/askAgent';
import { t } from '@/i18n';
import { useAsks } from '@/state/asks';
import { Button } from '@/ui/Button';
import { BusyLine } from '@/ui/Spinner';
import { type Block, blocksOf } from './blocks';
import styles from './chat.module.css';
import { AgentText, Asked, Notice, restart, Thought, Tools, TurnEnd, UserCard } from './Entries';
import type { Conversation } from './store';

/** Closer to the end than this counts as reading the latest. */
const NEAR = 24;
/** A list still moves this many ms after the wheel or the key that moved it. */
const BY_USER = 300;
/** Folding takes this many ms to show in the height of the list. */
const SETTLED = 100;
const UP_KEYS = ['ArrowUp', 'PageUp', 'Home'];
/** Where each conversation was left, so closing the panel does not lose the place. */
const places = new Map<string, number>();

interface Props {
  view: Conversation;
  agent: { name: string; signIn: string };
}

interface RowProps extends Props {
  block: Block;
  before: Block | undefined;
  isLast: boolean;
}

function Row({ block, before, view, agent, isLast }: RowProps) {
  const id = `${view.id}:${block.key}`;
  const offer = useTurnOffers(({ offers }) => offers[offerKey(view.id, block.key)]);
  if (block.kind === 'tools') return <Tools calls={block.calls} id={id} />;
  const { entry } = block;
  switch (entry.type) {
    case 'user':
      return <UserCard entry={entry} id={id} />;
    case 'text':
      return <AgentText entry={entry} />;
    case 'thought':
      return <Thought entry={entry} id={id} />;
    case 'asked':
      // While open it stands above the composer, where it is answered.
      return entry.open ? null : <Asked entry={entry} agent={agent.name} />;
    case 'notice':
      return (
        <Notice
          entry={entry}
          agent={agent}
          retry={
            isLast && !view.state.running && !view.state.alive
              ? () => restart(view.id, view.agent)
              : undefined
          }
          isStuck={!view.state.alive}
        />
      );
    case 'end':
      return (
        <TurnEnd
          entry={entry}
          isTold={before?.kind === 'entry' && before.entry.type === 'notice'}
          offer={offer}
        />
      );
    case 'tool':
      return null;
  }
}

export function Thread({ view, agent }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const blocks = useMemo(() => blocksOf(view.messages), [view.messages]);
  const isStuck = useRef(!places.has(view.id));
  const [isBehind, setBehind] = useState(false);
  const rows = useVirtualizer({
    count: blocks.length,
    getScrollElement: () => box.current,
    estimateSize: () => 56,
    getItemKey: (at) => blocks[at]?.key ?? at,
    initialOffset: places.get(view.id) ?? 0,
    overscan: 8,
  });
  const size = rows.getTotalSize();

  // biome-ignore lint/correctness/useExhaustiveDependencies: follows the end whenever the content grows
  useLayoutEffect(() => {
    const element = box.current;
    if (element && isStuck.current) element.scrollTop = element.scrollHeight;
  }, [size, view.state.running]);

  // A message just sent is what the user wants to see.
  const sent = view.messages.findLast((one) => one.entry.type === 'user')?.seq ?? 0;
  const lastSent = useRef(sent);
  useEffect(() => {
    if (sent > lastSent.current) {
      isStuck.current = true;
      if (box.current) box.current.scrollTop = box.current.scrollHeight;
    }
    lastSent.current = sent;
  }, [sent]);

  // A question opening below takes room from the conversation, whose end would go out of sight.
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      if (isStuck.current) element.scrollTop = element.scrollHeight;
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const wentUp = useRef(0);
  const goingUp = () => {
    wentUp.current = performance.now();
  };
  const seen = useRef({ top: 0, height: 0 });
  const scrolled = () => {
    const element = box.current;
    if (!element) return;
    const { scrollTop, scrollHeight } = element;
    const below = scrollHeight - scrollTop - element.clientHeight;
    // Only the user going up leaves the end. With more written, less room, or rows that turn out lower
    // than expected, the end is what moved.
    const isByUser =
      scrollHeight === seen.current.height || performance.now() - wentUp.current < BY_USER;
    if (below < NEAR) isStuck.current = true;
    else if (scrollTop < seen.current.top && isByUser) isStuck.current = false;
    seen.current = { top: scrollTop, height: scrollHeight };
    setBehind(!isStuck.current && below > element.clientHeight / 2);
    if (isStuck.current) places.delete(view.id);
    else places.set(view.id, element.scrollTop);
  };

  /** What is folded or unfolded stays under the pointer, and the rest makes room below it. */
  const staysHere = (event: MouseEvent) => {
    if (!(event.target as Element).closest('[aria-expanded], summary, [data-folds]')) return;
    isStuck.current = false;
    // The list has its new height only after the row is measured.
    setTimeout(scrolled, SETTLED);
  };

  const shown = rows.getVirtualItems();
  const top = rows.scrollOffset ?? 0;
  // The question being answered stays in sight while its long answer is read.
  const first = shown.find((one) => one.end > top)?.index ?? 0;
  const asked = blocks
    .slice(0, first + 1)
    .findLast((block) => block.kind === 'entry' && block.entry.type === 'user');
  const askedAt = asked ? shown.find((one) => one.key === asked.key) : undefined;
  const pinned = asked && (!askedAt || askedAt.start < top - 4) ? asked : null;
  const last = blocks.at(-1);
  const isWriting = last?.kind === 'entry' && last.entry.type === 'text';
  const isAskedByApp = useAsks(({ list }) => list.some((ask) => ask.chat === view.id));
  // While it waits for an answer it is not working, and the question right below says so.
  const isBusy =
    (view.state.running || view.state.starting) && !isAskedByApp && !view.state.questions.length;
  /** The button pressed goes away, and reading goes on by keyboard from here. */
  const goOn = () => box.current?.focus({ preventScroll: true });

  return (
    <div className={styles.threadBox}>
      {pinned?.kind === 'entry' && pinned.entry.type === 'user' && (
        <div className={styles.pinned}>
          <button
            type="button"
            title={pinned.entry.text}
            onClick={() => {
              rows.scrollToIndex(blocks.indexOf(pinned), { align: 'start' });
              goOn();
            }}
          >
            <span>{pinned.entry.text.replaceAll(/\s+/g, ' ')}</span>
          </button>
        </div>
      )}
      <section
        ref={box}
        className={styles.thread}
        onScroll={scrolled}
        onClickCapture={staysHere}
        onWheel={(event) => event.deltaY < 0 && goingUp()}
        onTouchMove={goingUp}
        onKeyDown={(event) => UP_KEYS.includes(event.key) && goingUp()}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: scrolled by keyboard
        tabIndex={0}
        aria-label={t('Conversation')}
      >
        <div className={styles.rows} style={{ height: size }}>
          {shown.map((row) => {
            const block = blocks[row.index];
            return (
              block && (
                <div
                  key={row.key}
                  ref={rows.measureElement}
                  data-index={row.index}
                  className={styles.row}
                  style={{ transform: `translateY(${row.start}px)` }}
                >
                  <Row
                    block={block}
                    before={blocks[row.index - 1]}
                    view={view}
                    agent={agent}
                    isLast={row.index >= blocks.length - 2}
                  />
                </div>
              )
            );
          })}
        </div>
        {isBusy && !isWriting && (
          <BusyLine size={12} className={styles.busy}>
            {view.state.starting ? t('Starting {agent}…', { agent: agent.name }) : t('Working…')}
          </BusyLine>
        )}
      </section>
      {isBehind && (
        <Button
          size="sm"
          icon={ArrowDown}
          className={styles.toEnd}
          onClick={() => {
            isStuck.current = true;
            if (box.current) box.current.scrollTop = box.current.scrollHeight;
            goOn();
          }}
        >
          {t('Latest')}
        </Button>
      )}
    </div>
  );
}
