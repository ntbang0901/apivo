import { Bot, CircleStop, ScrollText } from 'lucide-react';
import type { MouseEvent } from 'react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Tooltip } from '@/ui/Tooltip';
import { review } from '../parts/AgentReview';
import { useAgents, useAgentsOn } from '../parts/agentState';
import styles from './agent.module.css';
import { doing } from './words';
import { stopAgents, useWorking } from './working';

/** The status bar line while an agent works, with a way to stop it. */
export function AgentStatus() {
  const working = useWorking();
  const isOn = useAgentsOn();
  const [one, other] = working;
  if (!isOn || !one) return null;
  const words = other ? t('{count} agents are working', { count: working.length }) : doing(one);
  const stop = ({ detail, currentTarget }: MouseEvent<HTMLButtonElement>) => {
    // This button goes away; from the keyboard the next stop is the rest of the bar.
    if (detail === 0) currentTarget.closest('footer')?.querySelector('button')?.focus();
    stopAgents(other ? undefined : one.session);
  };
  return (
    <span className={styles.status}>
      <StatusButton title={t('Open agent activity')} onClick={() => showArea('drawer', 'agent')}>
        <span className={styles.dot} data-waiting={one.waiting || undefined} aria-hidden />
        <span className={styles.name}>{words}</span>
      </StatusButton>
      <StatusButton
        icon={CircleStop}
        title={other ? t('Stop all agents') : t('Stop the agent')}
        onClick={stop}
      />
    </span>
  );
}

/** On the row and the tab of an item: an agent is working on it, or changed it and it was not opened since. */
export function AgentMark({ id }: { id: string }) {
  const isWorking = useAgents((state) => state.working.some((one) => one.item === id));
  const isTouched = useAgents((state) => state.touched.includes(id));
  const isOn = useAgentsOn();
  if (!isOn || !(isWorking || isTouched)) return null;
  const words = isWorking ? t('An agent is working on this') : t('Changed by an agent');
  return (
    <Tooltip content={words}>
      <Bot
        size={12}
        role="img"
        aria-label={words}
        className={styles.mark}
        data-working={isWorking || undefined}
      />
    </Tooltip>
  );
}

/**
 * Above an open item whose own or inherited script still runs sealed. Also with agents turned off: the
 * script stays sealed, and nothing else would say why or let the user approve it.
 */
export function SealedNotice({ id }: { id: string }) {
  const scripts = useAgents((state) => state.scripts);
  const above = new Set<string>();
  for (let node = nodeOf(id); node; node = nodeOf(node.parent)) above.add(node.id);
  const script = scripts.find((one) => !one.approved && above.has(one.item));
  if (!script) return null;
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" icon={ScrollText} onClick={() => review(script)}>
          {t('Review script')}
        </Button>
      }
    >
      {t("A script an agent wrote runs sealed here: it can't read secrets until you approve it.")}
    </Banner>
  );
}
