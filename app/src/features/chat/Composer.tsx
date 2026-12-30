import { ArrowUp, AtSign, Settings2, Square, X } from 'lucide-react';
import { type DragEvent, type KeyboardEvent, useEffect, useId, useRef, useState } from 'react';
import type { ChatItem } from '@/engine/api';
import { call } from '@/engine/client';
import { ITEMS_DRAG } from '@/features/parts/dragTypes';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { showArea } from '@/shell/areas';
import { openSettings } from '@/state/settingsPage';
import { useTabs } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Menu } from '@/ui/Menu';
import styles from './chat.module.css';
import {
  attachable,
  type Choice,
  commandChoices,
  itemOfNode,
  kindWords,
  narrowed,
  openRequest,
  typing,
} from './choices';
import {
  attach,
  codeFolder,
  configure,
  detach,
  keyOf,
  send,
  setDraft,
  start,
  stop,
  unqueue,
  useChat,
} from './store';

const NONE: never[] = [];
/** An agent that has not stopped by then is not going to on its own. */
const PATIENCE = 5000;

type Sent = 'name' | 'written' | null;

/** Before a known secret goes to a model, the user says how it goes. */
async function howToSend(text: string): Promise<Sent> {
  const names = await call('chat.check', { text }).catch(() => []);
  if (!names.length) return 'written';
  const answer = await openDialog<Sent>((close) => (
    <Dialog
      title={t('This looks like the value of {name}', { name: names.join(', ') })}
      onClose={() => close(null)}
      onSubmit={() => close('name')}
      submitLabel={t('Send the variable name')}
      extra={<Button onClick={() => close('written')}>{t('Send as written')}</Button>}
    >
      <p>
        {t(
          'The agent does not need the value: it reads variables through the app, which hides secrets.',
        )}
      </p>
    </Dialog>
  ));
  return answer ?? null;
}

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

async function addFolder(): Promise<void> {
  const folder = await platform.pickFolder({ title: t('Which code should the agent read?') });
  if (folder) await configure({ folder });
}

function Options() {
  const view = useChat((state) => state.view);
  const folder = view?.state.folder ?? (view ? '' : codeFolder());
  return (
    <Menu
      items={[
        {
          label: folder ? t('Change code folder…') : t('Add code folder…'),
          onSelect: () => void addFolder(),
        },
        !!folder && {
          label: t('Remove code folder'),
          hint: folder,
          onSelect: () => void configure({ folder: '' }),
        },
        '-',
        { label: t('Agent activity'), onSelect: () => showArea('drawer', 'agent') },
        { label: t('Agent settings'), onSelect: () => openSettings('agents') },
      ]}
    >
      <IconButton label={t('Chat options')} icon={Settings2} size="sm" />
    </Menu>
  );
}

/** The model, the mode and whatever else the agent lets be chosen. */
function Choices() {
  const state = useChat((chat) => chat.view?.state);
  if (!state?.alive) return null;
  const { modes, settings } = state;
  const mode = modes?.all.find((one) => one.id === modes.current);
  return (
    <>
      {settings.map((setting) => {
        const current = setting.choices.find((one) => one.value === setting.current);
        return (
          <Menu
            key={setting.id}
            items={setting.choices.map((one) => ({
              label: one.name,
              checked: one.value === setting.current,
              onSelect: () => void configure({ setting: { id: setting.id, value: one.value } }),
            }))}
          >
            <button
              type="button"
              className={styles.choose}
              aria-label={`${setting.name}: ${current?.name ?? ''}`}
              title={setting.name}
            >
              {current?.name ?? setting.name}
            </button>
          </Menu>
        );
      })}
      {modes && mode && (
        <Menu
          items={modes.all.map((one) => ({
            label: one.name,
            checked: one.id === modes.current,
            onSelect: () => void configure({ mode: one.id }),
          }))}
        >
          <button
            type="button"
            className={styles.choose}
            aria-label={t('Mode: {name}', { name: mode.name })}
          >
            {mode.name}
          </button>
        </Menu>
      )}
    </>
  );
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
            onClick={() => unqueue(one.id)}
          />
        </li>
      ))}
    </ul>
  );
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
  const [isDragging, setDragging] = useState(false);
  const list = useId();

  const word = typing(text, caret);
  const found =
    word && closedAt !== text
      ? narrowed(word.sign === '@' ? all : commandChoices(commands), word.query)
      : NONE;
  const isPicking = found.length > 0;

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
  const choose = (picked: Choice) => {
    if (picked.command) {
      const typed = `/${picked.command.name} `;
      change(typed, typed.length);
    } else if (picked.item) {
      attach(picked.item);
      const start = text.slice(0, caret).lastIndexOf('@');
      change(text.slice(0, start) + text.slice(caret), start);
    }
    field.current?.focus();
  };
  const submit = async () => {
    const written = text.trim();
    if (!written) return;
    const how = await howToSend(written);
    if (how) await send(written, items, how === 'name');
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
      void submit();
    }
  };

  const takes = (event: DragEvent) => event.dataTransfer.types.includes(ITEMS_DRAG);
  const onDrop = (event: DragEvent) => {
    setDragging(false);
    if (!takes(event)) return;
    event.preventDefault();
    for (const id of JSON.parse(event.dataTransfer.getData(ITEMS_DRAG)) as string[]) {
      const item = itemOfNode(id);
      if (item) attach(item);
    }
    field.current?.focus();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: dropping is a shortcut for typing @
    <div
      className={styles.composer}
      data-dragging={isDragging || undefined}
      onDragOver={(event) => {
        if (!takes(event)) return;
        event.preventDefault();
        event.dataTransfer.dropEffect =
          event.dataTransfer.effectAllowed === 'move' ? 'move' : 'copy';
        setDragging(true);
      }}
      onDragLeave={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setDragging(false);
      }}
      onDrop={onDrop}
    >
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
              <span>{item.name}</span>
              <button
                type="button"
                aria-label={t('Remove {name}', { name: item.name })}
                onClick={() => detach(item.id)}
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
        rows={Math.min(10, Math.max(2, text.split('\n').length))}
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
        <Options />
        <IconButton
          label={t('Attach')}
          icon={AtSign}
          size="sm"
          onClick={() => {
            const next = `${text}${text && !/\s$/.test(text) ? ' ' : ''}@`;
            change(next, next.length);
            field.current?.focus();
          }}
        />
        <Choices />
        <span className={styles.spring} />
        {canForce ? (
          <Button size="sm" variant="danger" onClick={() => void stop(true)}>
            {t('Force quit')}
          </Button>
        ) : running ? (
          <IconButton
            label={t('Stop')}
            shortcut="Escape"
            icon={Square}
            size="sm"
            className={styles.send}
            onClick={() => void stop()}
          />
        ) : (
          <IconButton
            label={t('Send§message')}
            shortcut="Enter"
            icon={ArrowUp}
            size="sm"
            className={styles.send}
            disabled={!text.trim()}
            onClick={() => void submit()}
          />
        )}
      </div>
    </div>
  );
}
