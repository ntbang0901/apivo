import { useEffect, useLayoutEffect, useRef } from 'react';
import type { ChatQuestion } from '@/engine/api';
import { useChatAsks } from '@/features/parts/chatAsks';
import { t } from '@/i18n';
import { answerAsk, useAsks } from '@/state/asks';
import { Button } from '@/ui/Button';
import { visible } from '@/ui/visible';
import styles from './chat.module.css';
import { answer, keyOf, useChat, wantField } from './store';
import { Diffs } from './ToolCall';
import { asksWords, commandOf } from './words';

const REJECTS = ['rejectOnce', 'rejectAlways'];

/** The agent's own question: what it does outside the app, which the app cannot check or undo. */
export function OwnQuestion({
  question,
  agent,
  reply,
}: {
  question: ChatQuestion;
  agent: string;
  reply: (option: string | undefined) => void;
}) {
  const { tool, choices } = question;
  const command = commandOf(tool);
  // A changed file is already named above its changes.
  const changed = new Set(tool.content?.map((one) => (one.type === 'diff' ? one.path : '')));
  // Saying no comes first and takes the focus.
  const ordered = choices.toSorted(
    (a, b) => Number(!REJECTS.includes(a.kind)) - Number(!REJECTS.includes(b.kind)),
  );
  return (
    <section className={styles.own} aria-label={asksWords(tool, agent)}>
      <h3>{asksWords(tool, agent)}</h3>
      <div className={styles.ownBody}>
        {command ? (
          <pre className="selectable">{visible(command)}</pre>
        ) : (
          <p className="selectable">{visible(tool.title ?? '')}</p>
        )}
        {tool.locations
          ?.filter((path) => !changed.has(path))
          .map((path) => (
            <code key={path} className="selectable">
              {visible(path)}
            </code>
          ))}
        <Diffs call={tool} />
        <p className={styles.note}>{t("{app} doesn't control this and can't undo it.")}</p>
      </div>
      <div className={styles.answers}>
        {ordered.length === 0 && (
          <Button data-safe onClick={() => reply(undefined)}>
            {t('Cancel')}
          </Button>
        )}
        {ordered.map((one, at) => (
          <Button
            key={one.id}
            data-safe={at === 0 || undefined}
            variant={one.kind === 'allowOnce' ? 'primary' : 'default'}
            onClick={() => reply(one.id)}
          >
            {visible(one.name)}
          </Button>
        ))}
      </div>
    </section>
  );
}

/** Whether the user is writing somewhere, where the next key would answer if the focus moved. */
function isWriting(): boolean {
  const at = document.activeElement;
  if (at?.matches('[data-chat-input]')) {
    return Boolean(useChat.getState().drafts[keyOf(useChat.getState())]);
  }
  return Boolean(at?.closest('input, textarea, [contenteditable="true"]'));
}

/** Whatever waits for the user, standing right above the composer. */
export function Asking({ chat, agent }: { chat: string; agent: string }) {
  const box = useRef<HTMLDivElement>(null);
  const questions = useChat((state) => state.view?.state.questions);
  const asks = useAsks(({ list }) => list);
  const View = useChatAsks(({ View }) => View);
  const own = questions ?? [];
  const ofApp = asks.filter((ask) => ask.chat === chat && ask.about.type === 'agent');
  const newest = `${own.map((one) => one.id).join()}|${ofApp.map((one) => one.id).join()}`;

  useEffect(() => {
    if (newest === '|') return;
    requestAnimationFrame(() => {
      if (isWriting()) return;
      box.current?.querySelector<HTMLElement>('[data-safe], [data-first-focus]')?.focus();
    });
  }, [newest]);

  const isHeld = useRef(false);
  const count = own.length + ofApp.length;
  // An answered question goes with the keyboard in it, and a removed element sends no blur.
  useLayoutEffect(() => {
    if (count || !isHeld.current) return;
    isHeld.current = false;
    if (document.activeElement === document.body) wantField();
  }, [count]);

  if (!count) return null;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only follows where the keyboard is
    <div
      ref={box}
      className={styles.asking}
      onFocus={() => {
        isHeld.current = true;
      }}
      // WebKit does not focus a button pressed by mouse.
      onClickCapture={() => {
        isHeld.current = true;
      }}
      onBlur={() => {
        isHeld.current = false;
      }}
    >
      <p className={styles.waiting} role="status">
        {t('Waiting for your answer')}
      </p>
      {ofApp.map(
        (ask) =>
          View && <View key={ask.id} ask={ask} reply={(given) => void answerAsk(ask.id, given)} />,
      )}
      {own.map((question) => (
        <OwnQuestion
          key={question.id}
          question={question}
          agent={agent}
          reply={(option) => answer(question.id, option)}
        />
      ))}
    </div>
  );
}
