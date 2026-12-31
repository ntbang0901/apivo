import clsx from 'clsx';
import { ChevronRight, Circle, CircleCheck, CircleDot, Undo2 } from 'lucide-react';
import { useLayoutEffect, useRef, useState } from 'react';
import type { ChatEntry, ChatItem, ToolLine } from '@/engine/api';
import { call } from '@/engine/client';
import { review } from '@/features/parts/AgentReview';
import { useAgents } from '@/features/parts/agentState';
import type { TurnOffer } from '@/features/parts/askAgent';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { undoTurn } from '@/features/parts/undoTurn';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { Button } from '@/ui/Button';
import { Markdown } from '@/ui/Markdown';
import { toastError } from '@/ui/toast';
import { visible } from '@/ui/visible';
import styles from './chat.module.css';
import { ItemMark } from './ItemMark';
import { read, setUnfolded, startOver, useChat, wantField } from './store';
import { ToolCall } from './ToolCall';
import { asksWords, commandOf, limitWords, noticeWords, stopWords, summary } from './words';

type Entry<T extends ChatEntry['type']> = Extract<ChatEntry, { type: T }>;

function Items({ items }: { items: ChatItem[] }) {
  if (!items.length) return null;
  return (
    <ul className={styles.chips} aria-label={t('Attached')}>
      {items.map((item) => (
        <li key={`${item.kind}:${item.id}`} className={styles.chip} title={item.name}>
          <ItemMark item={item} />
          <span>{item.name}</span>
        </li>
      ))}
    </ul>
  );
}

function Plan({ plan, id }: { plan: Entry<'user'>['plan']; id: string }) {
  const isFolded = useChat(({ unfolded }) => unfolded[id] ?? false);
  if (!plan.length) return null;
  const done = plan.filter((one) => one.status === 'completed').length;
  return (
    <div className={styles.plan}>
      <button
        type="button"
        className={styles.fold}
        aria-expanded={!isFolded}
        onClick={() => setUnfolded(id, !isFolded)}
      >
        <ChevronRight size={13} data-open={!isFolded || undefined} aria-hidden />
        {t('Tasks {done}/{total}', { done, total: plan.length })}
      </button>
      {!isFolded && (
        <ul>
          {plan.map((one, at) => {
            const Icon = { completed: CircleCheck, in_progress: CircleDot }[one.status] ?? Circle;
            const status =
              { completed: t('Done'), in_progress: t('Doing') }[one.status] ?? t('To do');
            return (
              <li key={at} data-status={one.status}>
                <Icon size={13} role="img" aria-label={status} />
                <span>{one.content}</span>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

/** What was written, only its start when it is long: a pasted body would push the answer out of sight. */
function Written({ text, id }: { text: string; id: string }) {
  const isOpen = useChat(({ unfolded }) => unfolded[id] ?? false);
  const [isLong, setLong] = useState(false);
  const words = useRef<HTMLParagraphElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: measured again for other words
  useLayoutEffect(() => {
    const element = words.current;
    if (element && !isOpen) setLong(element.scrollHeight > element.clientHeight + 1);
  }, [text, isOpen]);
  return (
    <>
      <p
        ref={words}
        className={clsx('selectable', !isOpen && styles.beginning)}
        data-long={isLong || undefined}
      >
        {text}
      </p>
      {isLong && (
        <button
          type="button"
          className={styles.fold}
          aria-expanded={isOpen}
          onClick={() => setUnfolded(id, !isOpen)}
        >
          <ChevronRight size={13} data-open={isOpen || undefined} aria-hidden />
          {isOpen ? t('Show less') : t('Show all')}
        </button>
      )}
    </>
  );
}

export function UserCard({ entry, id }: { entry: Entry<'user'>; id: string }) {
  return (
    <div className={styles.user}>
      <Written text={entry.text} id={`${id}:text`} />
      <Items items={entry.items} />
      {entry.limits && <p className={styles.note}>{limitWords(entry.limits)}</p>}
      <Plan plan={entry.plan} id={`${id}:plan`} />
    </div>
  );
}

export function Thought({ entry, id }: { entry: Entry<'thought'>; id: string }) {
  const isOpen = useChat(({ unfolded }) => unfolded[id] ?? false);
  return (
    <div className={styles.thought}>
      <button
        type="button"
        className={styles.fold}
        aria-expanded={isOpen}
        onClick={() => setUnfolded(id, !isOpen)}
      >
        <ChevronRight size={13} data-open={isOpen || undefined} aria-hidden />
        {t('Thinking')}
      </button>
      {isOpen && <p className="selectable">{entry.text}</p>}
    </div>
  );
}

export function AgentText({ entry }: { entry: Entry<'text'> }) {
  return <Markdown source={entry.text} className={styles.answer} isUntrusted />;
}

/** Calls made one after another, folded into a line saying what they amounted to. */
export function Tools({ calls, id }: { calls: ToolLine[]; id: string }) {
  const isOpen = useChat(({ unfolded }) => unfolded[id] ?? false);
  const [only] = calls;
  if (calls.length === 1 && only) return <ToolCall call={only} id={`${id}:0`} />;
  const running = calls.filter((one) => one.status === 'pending' || one.status === 'in_progress');
  return (
    <div className={styles.group}>
      <button
        type="button"
        className={styles.fold}
        aria-expanded={isOpen}
        onClick={() => setUnfolded(id, !isOpen)}
      >
        <ChevronRight size={13} data-open={isOpen || undefined} aria-hidden />
        {summary(calls)}
      </button>
      {(isOpen ? calls : running).map((one) => (
        <ToolCall key={one.id} call={one} id={`${id}:${one.id}`} />
      ))}
    </div>
  );
}

/** The agent's own question and what was answered, kept in the conversation. */
export function Asked({ entry, agent }: { entry: Entry<'asked'>; agent: string }) {
  const command = commandOf(entry.tool);
  return (
    <div className={styles.asked}>
      <span>{asksWords(entry.tool, agent)}</span>
      {command ? (
        <pre className="selectable">{visible(command)}</pre>
      ) : (
        <span>{visible(entry.tool.title ?? '')}</span>
      )}
      {!entry.open && (
        <span className={styles.note}>
          {entry.answer
            ? t('Answered: {answer}', { answer: visible(entry.answer) })
            : t('Not answered')}
        </span>
      )}
    </div>
  );
}

/** Problems a fresh process may well get past. */
const RETRY = [
  'exited',
  'tooLong',
  'tooFast',
  'notProtocol',
  'silent',
  'refused',
  'signIn',
  'startFailed',
  'forced',
];

interface NoticeProps {
  entry: Pick<Entry<'notice'>, 'notice' | 'detail'>;
  agent: { name: string; signIn: string };
  /** Offered on the latest problem only, and only while there is no process to go on with. */
  retry?: (() => Promise<unknown>) | undefined;
  /** It came up while opening the conversation again, which may never work. */
  isStuck?: boolean;
}

export function Notice({ entry, agent, retry, isStuck = false }: NoticeProps) {
  const { notice, detail } = entry;
  const [isBusy, setBusy] = useState(false);
  const again = async () => {
    setBusy(true);
    await retry?.();
    setBusy(false);
  };
  // Not every agent says so when it no longer has the conversation.
  const mayBeGone = notice === 'gone' || (isStuck && notice === 'refused');
  return (
    <div className={styles.problem}>
      <p>{noticeWords(notice, agent.name)}</p>
      {detail.length > 0 && (
        <details>
          <summary className={styles.fold}>
            <ChevronRight size={13} aria-hidden />
            {t('Details')}
          </summary>
          <pre className="selectable">{visible(detail.join('\n'))}</pre>
        </details>
      )}
      <div className={styles.actions}>
        {notice === 'signIn' && (
          <Button size="sm" onClick={() => typeInTerminal(agent.signIn)}>
            {t('Open terminal')}
          </Button>
        )}
        {retry && RETRY.includes(notice) && (
          <Button size="sm" busy={isBusy} onClick={() => void again()}>
            {notice === 'signIn' ? t('Try again') : t('Restart')}
          </Button>
        )}
        {retry && mayBeGone && (
          <Button size="sm" onClick={startOver}>
            {t('Continue in a new chat')}
          </Button>
        )}
      </div>
    </div>
  );
}

/** Starts the process of this conversation again, without sending anything. */
export async function restart(chat: string, agent: string): Promise<void> {
  try {
    const { problem } = await call('chat.start', { agent, chat });
    if (useChat.getState().open !== chat) return;
    useChat.setState({ failure: problem ? { agent, ...problem } : null });
    await read();
    // The button is gone, and what comes next is a message.
    if (!problem) wantField();
  } catch (error) {
    toastError(t("Couldn't start the agent"), error);
  }
}

function goToTurn(turn: number): void {
  showArea('drawer', 'agent');
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      const section = document.querySelector<HTMLElement>(`[data-turn="${turn}"]`);
      section?.scrollIntoView({ block: 'nearest' });
      section?.focus({ preventScroll: true });
    }),
  );
}

interface TurnEndProps {
  entry: Entry<'end'>;
  /** Why it ended stands right above. */
  isTold: boolean;
  offer?: TurnOffer | undefined;
}

export function TurnEnd({ entry, isTold, offer }: TurnEndProps) {
  const [isBusy, setBusy] = useState(false);
  const turn = useAgents(({ turns }) => turns.find((one) => one.id === entry.turn));
  const sealed = useAgents(({ scripts }) =>
    scripts.find(
      (script) => !script.approved && turn?.steps.some((step) => step.item === script.item),
    ),
  );
  // Agent activity keeps turns for less time than a conversation is kept.
  const isForgotten = useAgents(({ isRead }) => isRead) && !turn;
  const stopped = isTold ? null : stopWords(entry.stop);
  if (!stopped && !entry.changed && !offer) return null;
  const undo = async () => {
    setBusy(true);
    const left = entry.turn !== null && (await undoTurn(entry.turn));
    setBusy(false);
    // What the user changed since is chosen where the steps are listed.
    if (
      left &&
      useAgents
        .getState()
        .turns.some(
          (one) => one.id === entry.turn && one.steps.some((step) => step.state === 'conflict'),
        )
    ) {
      goToTurn(entry.turn as number);
    }
  };
  return (
    <div className={styles.end}>
      {stopped && <span className={styles.note}>{stopped}</span>}
      {offer && (
        <Button size="sm" className={styles.offer} onClick={offer.run}>
          {offer.label()}
        </Button>
      )}
      {entry.changed > 0 && entry.turn !== null && (
        <div className={styles.changed}>
          <span>{t('Changed {count} {count:item|items}', { count: entry.changed })}</span>
          {!isForgotten && (
            <Button size="sm" onClick={() => goToTurn(entry.turn as number)}>
              {t('Review')}
            </Button>
          )}
          {turn?.undone && <span className={styles.note}>{t('Undone')}</span>}
          {!turn?.undone && !isForgotten && (
            <Button size="sm" icon={Undo2} busy={isBusy} onClick={() => void undo()}>
              {t('Undo turn')}
            </Button>
          )}
        </div>
      )}
      {sealed && (
        <div className={styles.changed}>
          <span>{t('A script the agent wrote stays sealed until you review it.')}</span>
          <Button size="sm" onClick={() => review(sealed)}>
            {t('Review script')}
          </Button>
        </div>
      )}
    </div>
  );
}
