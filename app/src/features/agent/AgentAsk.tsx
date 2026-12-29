import { useState } from 'react';
import { CompareView } from '@/editor/CompareView';
import type { AgentChange, AgentMove, AgentPair, Ask } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { SecretField } from '@/ui/SecretField';
import type { Reply } from '../parts/askInTurn';
import styles from './agent.module.css';

type About = Extract<Ask['about'], { type: 'agent' }>;

interface Props {
  about: About;
  reply: Reply;
}

const what = (change: AgentChange): string =>
  ({
    created: t('New'),
    changed: t('Changed'),
    moved: t('Moved'),
    deleted: t('To the trash'),
  })[change.what];

function Changes({ changes }: { changes: AgentChange[] }) {
  return (
    <ul className={styles.changes}>
      {changes.map((change, at) => (
        // Two new items may share a name, and the list never changes while shown.
        <li key={at}>
          <span className={styles.changeHead}>
            <span className={styles.what}>{what(change)}</span>
            <span className={styles.name}>{change.name}</span>
          </span>
          {change.what === 'moved' ? (
            <span className={styles.note}>
              {change.after
                ? t('Into {place}', { place: change.after })
                : t('Back to where it was')}
            </span>
          ) : (
            <div className={styles.compare}>
              <CompareView
                left={{ title: t('Before'), text: change.before }}
                right={{ title: t('After'), text: change.after }}
                layout="lines"
              />
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}

function Pairs({ pairs }: { pairs: AgentPair[] }) {
  if (!pairs.length) return null;
  return (
    <Banner kind="warn">
      {pairs.map(({ secret, origin }) => (
        <div key={`${secret} ${origin}`}>
          {secret
            ? t('You have never sent {secret} to {origin}.', { secret, origin })
            : t('You have never sent anything to {origin}.', { origin })}
        </div>
      ))}
    </Banner>
  );
}

/** Where requests would go instead, and what would go along. */
function Moves({ moves }: { moves: AgentMove[] }) {
  if (!moves.length) return null;
  return (
    <Banner kind="warn">
      {moves.map(({ from, to, secrets }) => (
        <div key={`${from} ${to}`}>
          {from
            ? t('Requests to {from} would go to {to}.', { from, to })
            : t('Requests would go to {to}.', { to })}
          {secrets.length > 0 && ` ${t('They carry {secrets}.', { secrets: secrets.join(', ') })}`}
        </div>
      ))}
    </Banner>
  );
}

function title(about: About): string {
  const { action, by } = about;
  switch (action.kind) {
    case 'connect':
      return t('Let {agent} work on this workspace?', { agent: by });
    case 'change':
      return t('{agent} wants to change the workspace', { agent: by });
    case 'sensitive':
      return t('{agent} wants to change where requests go or how they sign in', { agent: by });
    case 'send':
      return t('{agent} wants to send a request', { agent: by });
    case 'run':
      return t('{agent} wants to run requests', { agent: by });
    case 'settings':
      return t('{agent} wants to change app settings', { agent: by });
    case 'secret':
      return t('{agent} asks you to type a secret', { agent: by });
  }
}

function Body({ about }: { about: About }) {
  const { action } = about;
  switch (action.kind) {
    case 'connect':
      return (
        <p>
          {t(
            'Read only: it can look, with secrets hidden. Ask before changes: you are also asked before it edits, and before it sends anything that changes data.',
          )}
        </p>
      );
    case 'change':
      return <Changes changes={action.changes} />;
    case 'sensitive':
      return (
        <>
          <Moves moves={action.moves} />
          <Changes changes={action.changes} />
        </>
      );
    case 'send':
      return (
        <>
          <dl className={styles.facts}>
            <dt>Request</dt>
            <dd>{action.request}</dd>
            <dt>{t('Sends')}</dt>
            <dd className="mono selectable">
              {action.method} {action.url}
            </dd>
            <dt>Environment</dt>
            <dd>{action.environment ?? t('None')}</dd>
            {action.secrets.length > 0 && (
              <>
                <dt>{t('With')}</dt>
                <dd className="mono">{action.secrets.join(', ')}</dd>
              </>
            )}
          </dl>
          <Pairs pairs={action.newPairs} />
        </>
      );
    case 'run': {
      const unlisted = action.total / action.iterations - action.requests.length;
      return (
        <>
          <p>
            {t(
              '{total} {total:request|requests}, {changing} of them {changing:changes|change} data.',
              { total: action.total, changing: action.changing },
            )}
            {action.iterations > 1 &&
              ` ${t('Everything runs {count} times.', { count: action.iterations })}`}
          </p>
          <details>
            <summary>{t('Show requests')}</summary>
            <ul className={styles.lines}>
              {action.requests.map((line, at) => (
                <li key={at}>
                  <span className={styles.name}>{line.name}</span>
                  <span className="mono selectable">
                    {line.method} {line.url}
                  </span>
                </li>
              ))}
              {unlisted > 0 && <li>{t('{count} more', { count: unlisted })}</li>}
            </ul>
          </details>
          <Pairs pairs={action.newPairs} />
        </>
      );
    }
    case 'settings':
      return (
        <dl className={styles.facts}>
          {action.changes.map(({ name, before, after }) => (
            <div key={name} className={styles.setting}>
              <dt className="mono">{name}</dt>
              <dd className="mono">
                {before} → {after}
              </dd>
            </div>
          ))}
        </dl>
      );
    case 'secret':
      return (
        <p>
          {t('The value of {name} in {scope} stays in the app. The agent never sees it.', {
            name: action.name,
            scope: action.scope,
          })}
          {action.reason && <span className={styles.note}>{action.reason}</span>}
        </p>
      );
  }
}

/** Asks what an agent may do. The safe button has focus, so an accidental Enter allows nothing. */
export function AgentAsk({ about, reply }: Props) {
  const { action, forTurn, program, workspaceName } = about;
  const [value, setValue] = useState('');
  const [isSeen, setSeen] = useState(false);
  const deny = (
    <Button data-first-focus onClick={() => reply('deny')}>
      {action.kind === 'connect' ? t('Cancel') : t('Deny')}
    </Button>
  );
  const answers = (() => {
    switch (action.kind) {
      case 'connect':
        return (
          <>
            {deny}
            <Button onClick={() => reply('readOnly')}>{t('Read only')}</Button>
            <Button variant="primary" onClick={() => reply('once')}>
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
              onClick={() => reply({ filled: { value } })}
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
              <Button onClick={() => reply('turn')}>
                {action.kind === 'change'
                  ? t('Allow edits for this turn')
                  : t('Allow for this turn')}
              </Button>
            )}
            <Button variant="primary" onClick={() => reply('once')}>
              {t('Allow')}
            </Button>
          </>
        );
    }
  })();
  return (
    <Dialog
      size={action.kind === 'change' || action.kind === 'sensitive' ? 'lg' : 'md'}
      title={title(about)}
      description={t('Workspace {workspace}', { workspace: workspaceName })}
      onClose={() => reply('deny')}
      steady
      extra={<div className={styles.answers}>{answers}</div>}
    >
      <Body about={about} />
      {action.kind === 'secret' && (
        <SecretField
          label={action.name}
          value={value}
          onChange={setValue}
          seen={isSeen}
          onSeen={setSeen}
        />
      )}
      <p className={styles.note}>
        {t('An agent calling itself {agent}', { agent: about.by })}
        {program && <span className="mono"> · {program}</span>}
      </p>
    </Dialog>
  );
}
