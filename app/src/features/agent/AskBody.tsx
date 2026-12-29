import { ChevronRight } from 'lucide-react';
import { CompareView } from '@/editor/CompareView';
import type { AgentChange, AgentMove, AgentPair, Ask } from '@/engine/api';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { ShowMore, useFirst } from '../parts/ShowMore';
import { settingName, settingValue } from '../parts/settingWords';
import styles from './agent.module.css';

export type About = Extract<Ask['about'], { type: 'agent' }>;

const what = (change: AgentChange): string =>
  ({
    created: t('New'),
    changed: t('Changed'),
    moved: t('Moved'),
    deleted: t('To the trash'),
  })[change.what];

/** Each one is an editor of its own, so a folder of them at once would freeze the dialog. */
const PAGE = 20;

function Changes({ changes }: { changes: AgentChange[] }) {
  const { first, left, showMore } = useFirst(changes, PAGE);
  return (
    <ul className={styles.changes}>
      {first.map((change, at) => (
        // Two new items may share a name, and the list never changes while shown.
        <li key={at}>
          <span className={styles.changeHead}>
            <span className={styles.what}>{what(change)}</span>
            <span className={styles.name} title={change.name}>
              {namedOr(change.name)}
            </span>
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
      {left > 0 && (
        <li>
          <ShowMore left={left} onClick={showMore} />
        </li>
      )}
    </ul>
  );
}

/** This few fit without scrolling, so nothing is folded away. */
const FEW = 6;

function Requests({ action }: { action: Extract<About['action'], { kind: 'run' }> }) {
  const { total, changing, iterations, requests } = action;
  const unlisted = total / iterations - requests.length;
  return (
    <>
      <p>
        {changing
          ? t(
              '{total} {total:request|requests}, {changing} of them {changing:changes|change} data.',
              { total, changing },
            )
          : t('{total} {total:request|requests}, none of them changes data.', { total })}
        {iterations > 1 && ` ${t('Everything runs {count} times.', { count: iterations })}`}
      </p>
      <details className={styles.requests} open={requests.length <= FEW}>
        <summary>
          <ChevronRight size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
          {t('Requests to send')}
        </summary>
        <ul className={styles.lines}>
          {requests.map((line, at) => (
            <li key={at}>
              <span className={styles.name} title={line.name}>
                {namedOr(line.name)}
              </span>
              <span className={`selectable ${styles.address}`}>
                <MethodLabel method={line.method} /> <span className="mono">{line.url}</span>
              </span>
            </li>
          ))}
          {unlisted > 0 && <li>{t('{count} more', { count: unlisted })}</li>}
        </ul>
      </details>
    </>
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

/** The agent picks its own name. A long one would push what it asks for out of the title. */
const MOST = 40;
const brief = (name: string): string =>
  [...name].length > MOST
    ? `${[...name]
        .slice(0, MOST - 1)
        .join('')
        .trim()}…`
    : name;

export function titleOf({ action, by: name }: About): string {
  const by = brief(name);
  switch (action.kind) {
    case 'connect':
      return t('Let {agent} work on this workspace?', { agent: by });
    case 'change':
      return t('{agent} wants to change the workspace', { agent: by });
    case 'sensitive':
      return action.moves.length
        ? t('{agent} wants to change where requests go', { agent: by })
        : t('{agent} wants to change how requests are sent', { agent: by });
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

export function AskBody({ about }: { about: About }) {
  const { action } = about;
  switch (action.kind) {
    case 'connect':
      return (
        <dl className={styles.facts}>
          <dt>{t('Read only')}</dt>
          <dd>{t('It can look at requests and results. Secrets stay hidden.')}</dd>
          <dt>{t('Ask before changes')}</dt>
          <dd>
            {t(
              'It can also edit and send. You are asked before it edits, and before it sends anything that changes data.',
            )}
          </dd>
        </dl>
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
            <dt>URL</dt>
            <dd className={`selectable ${styles.address}`}>
              <MethodLabel method={action.method} /> <span className="mono">{action.url}</span>
            </dd>
            <dt>Environment</dt>
            <dd>{action.environment ?? t('None')}</dd>
            {action.secrets.length > 0 && (
              <>
                <dt>{t('Secrets§sent')}</dt>
                <dd className="mono">{action.secrets.join(', ')}</dd>
              </>
            )}
          </dl>
          <Pairs pairs={action.newPairs} />
        </>
      );
    case 'run':
      return (
        <>
          <Requests action={action} />
          <Pairs pairs={action.newPairs} />
        </>
      );
    case 'settings':
      return (
        <dl className={styles.facts}>
          {action.changes.map(({ name, before, after }) => (
            <div key={name} className={styles.setting}>
              <dt>{settingName(name)}</dt>
              <dd>
                {settingValue(name, before)} → {settingValue(name, after)}
              </dd>
            </div>
          ))}
        </dl>
      );
    case 'secret':
      return (
        <p className={styles.said}>
          {t('The value of {name} in {scope} stays in the app. The agent never sees it.', {
            name: action.name,
            scope: action.scope,
          })}
          {action.reason && <span className={styles.note}>{action.reason}</span>}
        </p>
      );
  }
}
