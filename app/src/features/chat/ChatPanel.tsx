import { ChevronDown, Copy, SquarePen } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { useAskedAgent } from '@/features/parts/askAgent';
import { useChatAsks } from '@/features/parts/chatAsks';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { plainText } from '@/ui/Markdown';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { Asking } from './Asking';
import { asText } from './blocks';
import { Composer } from './Composer';
import styles from './chat.module.css';
import { Notice, restart } from './Entries';
import { History } from './History';
import { Start } from './Start';
import { deliver } from './sending';
import {
  type Conversation,
  chooseAgent,
  ensureRead,
  read,
  show,
  startOver,
  stop,
  useChat,
} from './store';
import { Thread } from './Thread';
import { useItemDrop } from './useItemDrop';

/** Reads out what the agent says as each part of it is done, not letter by letter. */
function Announce({ view }: { view: Conversation }) {
  // What was there when the conversation was opened is history.
  const [seen] = useState(() => view.messages.at(-1)?.seq ?? 0);
  const done = view.messages.findLast(
    (one, at) =>
      one.entry.type === 'text' && (!view.state.running || at < view.messages.length - 1),
  );
  const source = done && done.seq > seen && done.entry.type === 'text' ? done.entry.text : '';
  const [said, setSaid] = useState('');
  useEffect(() => {
    let stale = false;
    if (source) void plainText(source).then((text) => !stale && setSaid(text));
    return () => {
      stale = true;
    };
  }, [source]);
  return (
    <div className="sr-only" aria-live="polite">
      {said}
    </div>
  );
}

/** Sends what another part of the app asked, once it is known which conversation takes it. */
function useRequest(): void {
  const request = useAskedAgent((state) => state.request);
  const isKnown = useChat(
    (state) => state.agents !== null && (!state.open || state.view?.id === state.open),
  );
  useEffect(() => {
    if (!request || !isKnown) return;
    useAskedAgent.setState({ request: null });
    void deliver(request);
  }, [request, isKnown]);
}

export function ChatPanel() {
  const open = useChat((state) => state.open);
  const view = useChat((state) => (state.view?.id === state.open ? state.view : null));
  const agents = useChat((state) => state.agents);
  const chosen = useChat((state) => state.agent);
  const failure = useChat((state) => state.failure);
  const problem = useChat((state) => state.problem);
  const box = useRef<HTMLDivElement>(null);
  const drop = useItemDrop(() =>
    box.current?.querySelector<HTMLElement>('[data-chat-input]')?.focus(),
  );

  useEffect(ensureRead, []);
  useRequest();
  // Questions of the conversation on screen are answered here, the others in dialogs.
  useEffect(() => {
    useChatAsks.setState({ onScreen: open });
    return () => useChatAsks.setState({ onScreen: null });
  }, [open]);

  const id = view?.agent ?? chosen;
  const agent = agents?.find((one) => one.id === id);
  const agentName = (of: string) => agents?.find((one) => one.id === of)?.name ?? of;
  const known = { name: agentName(id ?? ''), signIn: agent?.signIn ?? '' };
  const isNew = !view?.messages.length;
  const ready = agents?.filter((one) => one.state === 'ready') ?? [];

  const onKeyDown = (event: KeyboardEvent) => {
    // Menus stand elsewhere in the page and close themselves.
    if (event.key !== 'Escape' || event.defaultPrevented) return;
    if (!box.current?.contains(event.target as Node)) return;
    if (!view?.state.running && !view?.state.starting) return;
    event.preventDefault();
    event.stopPropagation();
    void stop();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: Esc stops the agent from anywhere in the chat
    <div ref={box} className={styles.panel} onKeyDown={onKeyDown} {...drop}>
      <header className={styles.head}>
        <h3 title={view?.title}>{view?.title || t('New chat')}</h3>
        {isNew && agent ? (
          <Menu
            items={[
              ...ready.map((one) => ({
                label: one.name,
                checked: one.id === chosen,
                onSelect: () => chooseAgent(one.id),
              })),
              '-',
              {
                label: t('Set up agents…'),
                onSelect: () => {
                  show(null);
                  useChat.setState({ isListed: true });
                },
              },
            ]}
          >
            <button
              type="button"
              className={styles.choose}
              aria-label={t('Agent: {name}', { name: agent.name })}
            >
              {agent.name}
              <ChevronDown size={12} aria-hidden />
            </button>
          </Menu>
        ) : (
          view && <span className={styles.note}>{known.name}</span>
        )}
        <IconButton
          label={t('Copy conversation')}
          icon={Copy}
          size="sm"
          disabled={isNew}
          onClick={() => view && void copyText(asText(view.messages, known.name))}
        />
        <IconButton label={t('New chat')} icon={SquarePen} size="sm" onClick={() => show(null)} />
        <History agentName={agentName} />
      </header>

      {open && problem && (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={() => void read()}>
              {t('Try again')}
            </Button>
          }
        >
          {problem}
        </Banner>
      )}
      {view && !isNew ? (
        <>
          <Thread key={view.id} view={view} agent={known} />
          <Announce key={`said:${view.id}`} view={view} />
        </>
      ) : (
        <Start />
      )}

      {view?.state.readOnly ? (
        <Banner
          actions={
            <Button size="sm" onClick={startOver}>
              {t('Continue in a new chat')}
            </Button>
          }
        >
          {t("{agent} can't open this conversation again, so it can only be read.", {
            agent: known.name,
          })}
        </Banner>
      ) : (
        (view || agent) && (
          <>
            {view && failure && (
              <Notice
                entry={failure}
                agent={known}
                retry={() => void restart(view.id, view.agent)}
                isStuck
              />
            )}
            {view && <Asking chat={view.id} agent={known.name} />}
            <Composer agent={known.name} />
          </>
        )
      )}
      {view?.state.usage && view.state.usage.size > 0 && (
        <p className={styles.usage}>
          {t('Context {percent}% used', {
            percent: Math.round((view.state.usage.used / view.state.usage.size) * 100),
          })}
        </p>
      )}
    </div>
  );
}
