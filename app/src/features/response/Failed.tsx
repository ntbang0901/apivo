import { Ban, CircleSlash, FileWarning, Logs, PlugZap, RotateCw } from 'lucide-react';
import type { SendReport, SendState } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { contributions } from '@/shell/registry';
import { useDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { Badge } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import { AskAi } from '../parts/AskAi';
import { debugRequest } from '../parts/agentAsk/actions';
import { send } from '../request/UrlBar';
import styles from './Failed.module.css';
import { fixesFor } from './fixes';

const ICONS = {
  answered: PlugZap,
  failed: PlugZap,
  notSent: FileWarning,
  skipped: CircleSlash,
  cancelled: Ban,
};

const titles = (): Record<SendState, string> => ({
  answered: '',
  failed: t('No response received'),
  notSent: t("The request wasn't sent"),
  skipped: t('A script skipped this request'),
  cancelled: t('This send was canceled'),
});

/** Why there is no response, and how to fix it right here. */
export function Failed({ id, report }: { id: string; report: SendReport }) {
  const { error, state, hops } = report;
  const isRequest = useDoc(id)?.kind === 'request';
  const isFailure = state === 'failed' || state === 'notSent';
  const fromFeatures = contributions('sendFixes').flatMap(({ steps }) => steps(id, report));
  return (
    <EmptyState
      icon={ICONS[state]}
      title={titles()[state]}
      actions={
        <>
          {fromFeatures.map(({ label, primary, run }) => (
            <Button key={label} variant={primary ? 'primary' : 'default'} onClick={run}>
              {label}
            </Button>
          ))}
          <Button icon={RotateCw} onClick={() => void send(id)}>
            {t('Send again')}
          </Button>
          {/* If it failed after the headers arrived, what was received is in the Network section. */}
          {hops.at(-1)?.response && (
            <Button onClick={() => showSection('response', id, 'network')}>
              {t('View Network')}
            </Button>
          )}
          {fixesFor(id, report).map(({ label, run }) => (
            <Button key={label} onClick={run}>
              {label}
            </Button>
          ))}
          {isRequest && isFailure && (
            <AskAi
              size="md"
              tooltip={t('Ask an agent why this request failed')}
              onAsk={() => void debugRequest(id)}
            />
          )}
          {state === 'failed' && contributions('drawers').some((one) => one.id === 'console') && (
            <Button variant="ghost" icon={Logs} onClick={() => showArea('drawer', 'console')}>
              {t('Open Console')}
            </Button>
          )}
        </>
      }
    >
      {error && (
        <div className={styles.why}>
          <p className="selectable">
            {/* The code already has its own label below. */}
            {sentence(error.message.replace(` (${error.code})`, ''))}
          </p>
          {error.hint && <p className={styles.hint}>{sentence(error.hint)}</p>}
          {error.code && <Badge>{error.code}</Badge>}
        </div>
      )}
    </EmptyState>
  );
}
