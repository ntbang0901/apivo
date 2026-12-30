import { ArrowUp, AtSign, Square, X } from 'lucide-react';
import {
  type KeyboardEvent,
  type MouseEvent,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import type { ChatItem } from '@/engine/api';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import styles from './chat.module.css';
import {
  attachable,
  type Choice,
  commandChoices,
  kindWords,
  narrowed,
  openRequest,
  typing,
} from './choices';
import { isWritingElsewhere } from './focus';
import { ItemMark } from './ItemMark';
import { Choices, Options, Usage } from './Options';
import { say } from './sending';
import { attach, detach, keyOf, setDraft, start, stop, unqueue, useChat, wantField } from './store';

const NONE: never[] = [];
/** An agent that has not stopped by then is not going to on its own. */
const PATIENCE = 5000;

function useForced(since: number | null): boolean {
  const [isDue, setDue] = useState(false);
  useEffect(() => {
    setDue(false);
    if (since === null) return;
    const left = since + PATIENCE - Date.now();
    const timer = setTimeout(() => setDue(true), Math.max(0, left));
    return () => clearTimeout(timer);
  }, [since]);
  return isDue;
}

function Queue() {
  const queue = useChat((state) => state.view?.state.queue ?? NONE);
  if (!queue.length) return null;
  return (
    <ul className={styles.queue} aria-label={t('Waiting to be sent')}>
      {queue.map((one) => (
        <li key={one.id}>
          <span title={one.text}>{one.text}</span>
          <IconButton
            label={t('Do not send: {text}', { text: one.text })}
            tooltip={t('Do not send')}
            icon={X}
            size="sm"
            onClick={() => {
              unqueue(one.id);
              wantField();
            }}
          />
        </li>
      ))}
    </ul>
  );
}

/** As tall as what is written, wrapped lines included. The limits are in the style sheet. */
function useFitting(field: RefObject<HTMLTextAreaElement | null>, text: string): void {
  // biome-ignore lint/correctness/useExhaustiveDependencies: the text decides the height
  useLayoutEffect(() => {
    if (field.current) fit(field.current);
  }, [field, text]);
  // Text wraps differently in a wider or narrower panel.
  useEffect(() => {
    const element = field.current;
    if (!element) return;
    let width = element.clientWidth;
    const observer = new ResizeObserver(() => {
      if (element.clientWidth === width) return;
      width = element.clientWidth;
      fit(element);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [field]);
}

function fit(element: HTMLTextAreaElement): void {
  const { scrollTop } = element;
  element.style.height = 'auto';
  element.style.height = `${element.scrollHeight}px`;
  element.scrollTop = scrollTop;
}

/** Takes the keyboard when something in the chat asked for it, unless the user is writing elsewhere. */
function useWanted(field: RefObject<HTMLTextAreaElement | null>): void {
  const isWanted = useChat((state) => state.isFieldWanted);
  useEffect(() => {
    if (!isWanted) return;
    useChat.setState({ isFieldWanted: false });
    if (!isWritingElsewhere()) field.current?.focus();
  }, [isWanted, field]);
}

export function Composer({ agent }: { agent: string }) {
  const text = useChat((state) => state.drafts[keyOf(state)] ?? '');
  const attached = useChat((state) => state.attached[keyOf(state)] ?? NONE);
  const dropped = useChat((state) => state.dropped[keyOf(state)] ?? NONE);
  const commands = useChat((state) => state.view?.state.commands ?? NONE);
  const running = useChat(
    (state) => state.view?.state.running || state.view?.state.starting || false,
  );
  const stoppingSince = useChat((state) => state.view?.state.stoppingSince ?? null);
  const canForce = useForced(stoppingSince);
  // Subscribed so the chip follows the tab being looked at.
  useTabs((state) => state.active);
  const open = openRequest();
  const auto =
    open && !dropped.includes(open.id) && !attached.some((one) => one.id === open.id) ? open : null;
  const items: ChatItem[] = auto ? [auto, ...attached] : attached;

  const field = useRef<HTMLTextAreaElement>(null);
  const [caret, setCaret] = useState(0);
  const [all, setAll] = useState<Choice[]>(NONE);
  const [at, setAt] = useState(0);
  const [closedAt, setClosedAt] = useState<string | null>(null);
  const list = useId();

  const word = typing(text, caret);
  const found =
    word && closedAt !== text
      ? narrowed(word.sign === '@' ? all : commandChoices(commands), word.query)
      : NONE;
  const isPicking = found.length > 0;
  /** Where the caret goes once the text put in for the user is in the field. */
  const put = useRef<number | null>(null);

  useFitting(field, text);
  useWanted(field);
  useLayoutEffect(() => {
    if (put.current === null) return;
    field.current?.setSelectionRange(put.current, put.current);
    put.current = null;
  });

  const sign = word?.sign;
  useEffect(() => {
    if (sign !== '@') return;
    let stale = false;
    void attachable().then((next) => !stale && setAll(next));
    return () => {
      stale = true;
    };
  }, [sign]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new word starts at the first match
  useEffect(() => setAt(0), [word?.query, sign]);

  const change = (next: string, position: number) => {
    setDraft(next);
    setCaret(position);
  };
  /** Changes the text for the user, whose caret would otherwise jump to the end. */
  const insert = (next: string, position: number) => {
    field.current?.focus();
    put.current = position;
    change(next, position);
  };
  const choose = (picked: Choice) => {
    if (picked.command) {
      const typed = `/${picked.command.name} `;
      insert(typed, typed.length);
    } else if (picked.item) {
      attach(picked.item);
      const start = text.slice(0, caret).lastIndexOf('@');
      insert(text.slice(0, start) + text.slice(caret), start);
    }
  };
  const mention = () => {
    const position = field.current?.selectionStart ?? text.length;
    const before = text.slice(0, position);
    const sign = before && !/\s$/.test(before) ? ' @' : '@';
    insert(before + sign + text.slice(position), position + sign.length);
  };
  const submit = () => {
    void say(items);
    field.current?.focus();
  };

  const onKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    // Enter and the arrows belong to the input method while it is composing a word.
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    const picked = found[at];
    if (isPicking && picked) {
      const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
      if (step) setAt((at + step + found.length) % found.length);
      else if (event.key === 'Enter' || event.key === 'Tab') choose(picked);
      else if (event.key === 'Escape') setClosedAt(text);
      else return;
      event.preventDefault();
      event.stopPropagation();
    } else if (event.key === 'Enter' && !event.shiftKey) {
      event.preventDefault();
      submit();
    }
  };

  // The whole block looks like the field, so pressing anywhere in it writes in the field.
  const onMouseDown = (event: MouseEvent) => {
    if ((event.target as Element).closest('button, textarea, [role="listbox"]')) return;
    event.preventDefault();
    field.current?.focus();
  };
  const canSend = text.trim() !== '';

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: the field in it is reached by keyboard
    <div className={styles.composer} onMouseDown={onMouseDown}>
      <Queue />
      {isPicking && (
        <div
          className={styles.picker}
          role="listbox"
          id={list}
          aria-label={word?.sign === '@' ? t('Attach') : t('Commands of {agent}', { agent })}
        >
          <div className={styles.pickerHead} aria-hidden>
            {word?.sign === '@' ? t('Attach') : t('Commands of {agent}', { agent })}
          </div>
          {found.map((one, index) => (
            <button
              key={one.key}
              id={`${list}-${index}`}
              type="button"
              role="option"
              tabIndex={-1}
              aria-selected={index === at}
              ref={
                index === at
                  ? (element) => element?.scrollIntoView({ block: 'nearest' })
                  : undefined
              }
              // Keeps the caret in the field, which the choice edits.
              onMouseDown={(event) => event.preventDefault()}
              onMouseMove={() => setAt(index)}
              onClick={() => choose(one)}
            >
              {one.item && <ItemMark item={one.item} />}
              <span>{one.label}</span>
              <small>{one.hint}</small>
            </button>
          ))}
        </div>
      )}
      {items.length > 0 && (
        <ul className={styles.chips} aria-label={t('Attached')}>
          {items.map((item) => (
            <li
              key={`${item.kind}:${item.id}`}
              className={styles.chip}
              title={`${kindWords(item.kind)}: ${item.name}`}
            >
              <ItemMark item={item} />
              <span>{item.name}</span>
              <button
                type="button"
                aria-label={t('Remove {name}', { name: item.name })}
                onClick={() => {
                  detach(item.id);
                  wantField();
                }}
              >
                <X size={11} aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}
      <textarea
        ref={field}
        data-chat-input
        className={styles.input}
        rows={2}
        value={text}
        aria-label={t('Message to {agent}', { agent })}
        placeholder={
          running
            ? t('Type the next message; Enter queues it')
            : t('Ask {agent}. @ attaches, / for commands', { agent })
        }
        aria-controls={isPicking ? list : undefined}
        aria-activedescendant={isPicking ? `${list}-${at}` : undefined}
        // Starting on the first focus gets the models and commands ready before the message is written.
        onFocus={() => !useChat.getState().failure && void start()}
        onChange={(event) => change(event.target.value, event.target.selectionStart)}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
        onKeyDown={onKeyDown}
      />
      <div className={styles.bar}>
        <Options agent={agent} />
        <IconButton
          label={t('Attach')}
          icon={AtSign}
          size="sm"
          // The caret stays where it is, which is where the sign goes.
          onMouseDown={(event) => event.preventDefault()}
          onClick={mention}
        />
        <Choices />
        <span className={styles.spring} />
        <Usage />
        {running && canSend && !canForce && (
          <IconButton
            label={t('Queue message')}
            shortcut="Enter"
            icon={ArrowUp}
            size="sm"
            className={styles.send}
            onClick={submit}
          />
        )}
        {canForce ? (
          <Button
            size="sm"
            variant="danger"
            onClick={() => {
              void stop(true);
              wantField();
            }}
          >
            {t('Force quit')}
          </Button>
        ) : running ? (
          <IconButton
            label={t('Stop')}
            shortcut="Escape"
            icon={Square}
            size="sm"
            className={styles.stop}
            onClick={() => {
              void stop();
              wantField();
            }}
          />
        ) : (
          <IconButton
            label={t('Send§message')}
            shortcut="Enter"
            icon={ArrowUp}
            size="sm"
            className={styles.send}
            disabled={!canSend}
            onClick={submit}
          />
        )}
      </div>
    </div>
  );
}
