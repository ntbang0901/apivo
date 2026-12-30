import { type FormEvent, useRef, useState } from 'react';
import type { AskAnswer } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { SecretField } from '@/ui/SecretField';
import type { Reply } from '../parts/askInTurn';
import type { InlineAskProps } from '../parts/chatAsks';
import { type About, AskBody, titleOf } from './AskBody';
import styles from './agent.module.css';

interface Props {
  about: About;
  reply: Reply;
}

/**
 * The question can come up under a hand that is typing or clicking. A key or click within this many ms was
 * meant for what was there before.
 */
const TOO_SOON = 500;

/** The answers to choose from, the field for a secret, and who is asking. */
function useAnswering({ about, reply }: { about: About; reply: (answer: AskAnswer) => void }) {
  const { action, forTurn, program } = about;
  const since = useRef(Date.now());
  const [value, setValue] = useState('');
  const [isSeen, setSeen] = useState(false);
  const isMeant = () => Date.now() - since.current >= TOO_SOON;
  const answer = (given: AskAnswer) => {
    if (isMeant()) reply(given);
  };
  const isSecret = action.kind === 'secret';
  const saveSecret = () => value && answer({ filled: { value } });
  const deny = (
    <Button data-first-focus={isSecret ? undefined : true} onClick={() => answer('deny')}>
      {action.kind === 'connect' ? t('Cancel') : t('Deny')}
    </Button>
  );
  const answers = (() => {
    switch (action.kind) {
      case 'connect':
        return (
          <>
            {deny}
            <Button onClick={() => answer('readOnly')}>{t('Read only')}</Button>
            <Button variant="primary" onClick={() => answer('once')}>
              {t('Ask before changes')}
            </Button>
          </>
        );
      case 'secret':
        return (
          <>
            {deny}
            <Button
              variant="primary"
              unavailable={value ? undefined : t('Type a value first')}
              onClick={saveSecret}
            >
              {t('Save secret')}
            </Button>
          </>
        );
      default:
        return (
          <>
            {deny}
            {forTurn && (
              <Button onClick={() => answer('turn')}>
                {action.kind === 'change'
                  ? t('Allow edits for this turn')
                  : t('Allow for this turn')}
              </Button>
            )}
            <Button variant="primary" onClick={() => answer('once')}>
              {t('Allow')}
            </Button>
          </>
        );
    }
  })();
  const body = (
    <>
      <AskBody about={about} />
      {isSecret && (
        <form
          onSubmit={(event: FormEvent) => {
            event.preventDefault();
            saveSecret();
          }}
        >
          <SecretField
            label={action.name}
            value={value}
            onChange={(typed) => isMeant() && setValue(typed)}
            seen={isSeen}
            onSeen={setSeen}
            firstFocus
          />
        </form>
      )}
      <p className={styles.note}>
        {t('An agent calling itself {agent}', { agent: about.by })}
        {program && (
          <>
            {' · '}
            <span className={styles.program}>{program}</span>
          </>
        )}
      </p>
    </>
  );
  return { answers, body, deny: () => answer('deny') };
}

/** Asks what an agent may do. The safe button has focus, so an accidental Enter allows nothing. */
export function AgentAsk(props: Props) {
  const { about } = props;
  const { answers, body, deny } = useAnswering(props);
  return (
    <Dialog
      size={about.action.kind === 'change' || about.action.kind === 'sensitive' ? 'lg' : 'md'}
      title={titleOf(about)}
      description={t('Workspace {workspace}', { workspace: about.workspaceName })}
      onClose={deny}
      steady
      extra={<div className={styles.answers}>{answers}</div>}
    >
      {body}
    </Dialog>
  );
}

function Inline({ about, reply }: { about: About; reply: InlineAskProps['reply'] }) {
  const { answers, body } = useAnswering({ about, reply });
  return (
    <section className={styles.inline} aria-label={titleOf(about)}>
      <h3 className={styles.inlineTitle}>{titleOf(about)}</h3>
      <div className={styles.inlineBody}>{body}</div>
      <div className={styles.answers}>{answers}</div>
    </section>
  );
}

/** The same question inside the conversation whose agent raised it. */
export function AgentAskInline({ ask, reply }: InlineAskProps) {
  return ask.about.type === 'agent' ? <Inline about={ask.about} reply={reply} /> : null;
}
