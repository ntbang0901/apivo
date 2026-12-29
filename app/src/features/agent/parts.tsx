import { Bot, CircleStop, ScrollText } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { review } from '../parts/AgentReview';
import { useAgents, useAgentsOn } from '../parts/agentState';
import { doing, stopAgents } from './Activity';
import styles from './agent.module.css';

/** The status bar line while an agent works, with a way to stop it. */
export function AgentStatus() {
  const working = useAgents((state) => state.working);
  const isOn = useAgentsOn();
  const one = working[0];
  if (!isOn || !one) return null;
  return (
    <span className={styles.status} role="status">
      <button type="button" className={styles.link} onClick={() => showArea('drawer', 'agent')}>
        <span className={styles.dot} aria-hidden />
        <span className={styles.name}>{doing(one)}</span>
      </button>
      <IconButton
        label={t('Stop the agent')}
        icon={CircleStop}
        size="sm"
        onClick={() => stopAgents(one.session)}
      />
    </span>
  );
}

/** The dot on a tree row an agent changed, until it is opened. */
export function AgentMark({ id }: { id: string }) {
  const isTouched = useAgents((state) => state.touched.includes(id));
  const isOn = useAgentsOn();
  if (!isOn || !isTouched) return null;
  return <Bot size={12} role="img" aria-label={t('Changed by an agent')} className={styles.mark} />;
}

/** Above an open item whose own or inherited script still runs sealed. */
export function SealedNotice({ id }: { id: string }) {
  const scripts = useAgents((state) => state.scripts);
  const isOn = useAgentsOn();
  if (!isOn) return null;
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
