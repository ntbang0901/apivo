import { Check, ExternalLink } from 'lucide-react';
import type { ChatAgent } from '@/engine/api';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { openSettings } from '@/state/settingsPage';
import { Button } from '@/ui/Button';
import { toastError } from '@/ui/toast';
import styles from './chat.module.css';
import { chooseAgent, install, look, useChat } from './store';

const NODE = 'https://nodejs.org/en/download';

function visit(url: string): void {
  platform.openExternal(url).catch((error) => toastError(t("Couldn't open the link"), error));
}

/** What an agent is missing, and the one thing to do about it. */
function State({ agent }: { agent: ChatAgent }) {
  const chosen = useChat((state) => state.agent);
  const installing = useChat((state) => state.installing);
  const { name, state, needs, page, bridge } = agent;
  switch (state) {
    case 'ready':
      return (
        <>
          <p>{t('Ready')}</p>
          {chosen === agent.id ? (
            <span className={styles.note}>
              <Check size={14} aria-hidden /> {t('In use')}
            </span>
          ) : (
            <Button size="sm" onClick={() => chooseAgent(agent.id)}>
              {t('Use {agent}', { agent: name })}
            </Button>
          )}
        </>
      );
    case 'missing':
      return (
        <>
          <p>{t('Not found on this computer')}</p>
          <Button size="sm" icon={ExternalLink} onClick={() => visit(page)}>
            {t('Get {agent}', { agent: name })}
          </Button>
        </>
      );
    case 'outdated':
      return (
        <>
          <p>
            {needs
              ? t('Too old. Version {needs} or newer is needed.', { needs })
              : t('Too old to chat with. Update it to the latest version.')}
          </p>
          <Button size="sm" icon={ExternalLink} onClick={() => visit(page)}>
            {t('How to update')}
          </Button>
        </>
      );
    case 'needsNode':
      return (
        <>
          <p>{t('Needs Node {needs} or newer', { needs: needs ?? '' })}</p>
          <Button size="sm" icon={ExternalLink} onClick={() => visit(NODE)}>
            {t('Get Node')}
          </Button>
        </>
      );
    case 'needsBridge':
      return (
        <>
          <p>{t('Needs a small bridge program. Nothing is installed until you press Install.')}</p>
          {bridge && (
            <dl>
              <dt>{t('Package')}</dt>
              <dd className="selectable">
                {bridge.package} {bridge.version}
              </dd>
              <dt>{t('From')}</dt>
              <dd className="selectable">{bridge.source}</dd>
              <dt>{t('Into')}</dt>
              <dd className="selectable">{bridge.folder}</dd>
            </dl>
          )}
          <Button size="sm" busy={installing === agent.id} onClick={() => void install(agent.id)}>
            {t('Install§bridge')}
          </Button>
        </>
      );
  }
}

export function Agents({ agents }: { agents: ChatAgent[] }) {
  const isLooking = useChat((state) => state.isLooking);
  return (
    <div className={styles.agents}>
      <ul>
        {agents.map((agent) => (
          <li key={agent.id} data-agent={agent.id}>
            <h4>
              {agent.name} {agent.version && <small>{agent.version}</small>}
            </h4>
            <State agent={agent} />
          </li>
        ))}
      </ul>
      <Button
        size="sm"
        variant="ghost"
        className={styles.again}
        busy={isLooking}
        onClick={() => void look(true)}
      >
        {t('Look again')}
      </Button>
      <p className={styles.note}>
        {t('Using Claude Code? Connect it from your terminal instead.')}{' '}
        <button type="button" className={styles.link} onClick={() => openSettings('agents')}>
          {t('Show how')}
        </button>
      </p>
    </div>
  );
}
