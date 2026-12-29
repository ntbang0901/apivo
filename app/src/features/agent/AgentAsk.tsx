import { type FormEvent, useRef, useState } from 'react';
import type { AskAnswer } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { SecretField } from '@/ui/SecretField';
import type { Reply } from '../parts/askInTurn';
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

/** Asks what an agent may do. The safe button has focus, so an accidental Enter allows nothing. */
export function AgentAsk({ about, reply }: Props) {
  const { action, forTurn, program, workspaceName } = about;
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
  return (
    <Dialog
      size={action.kind === 'change' || action.kind === 'sensitive' ? 'lg' : 'md'}
      title={titleOf(about)}
      description={t('Workspace {workspace}', { workspace: workspaceName })}
      onClose={() => answer('deny')}
      steady
      extra={<div className={styles.answers}>{answers}</div>}
    >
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
    </Dialog>
  );
}
