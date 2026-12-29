import { type ReactNode, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { ScriptPhase } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import styles from './ScriptQuestion.module.css';

export type Allowed = 'once' | 'always' | 'deny';

/** Which script is asking, as the engine says in the question. */
export interface AskingScript {
  owner: string;
  single: boolean;
  place: string;
  source: string;
  phase: ScriptPhase;
  request: string;
  changed: boolean;
}

interface Props {
  title: string;
  about: AskingScript;
  /** What the script wants to do. */
  wants: string;
  /** Adds some `dt` and `dd` lines after the common ones. */
  more?: ReactNode;
  /** What could happen if allowed. */
  risk: string;
  close: (answer: Allowed) => void;
  /** Sets the question aside to look at something else, only where it can be reopened. */
  later: (() => void) | undefined;
}

/**
 * Asks whether to let a script do something. The safe button has focus, so an accidental Enter allows
 * nothing.
 */
export function ScriptQuestion({ title, about, wants, more, risk, close, later }: Props) {
  const { owner, single, place, source, phase, request, changed } = about;
  const [isReading, setIsReading] = useState(changed);
  return (
    <Dialog
      size="md"
      title={title}
      onClose={() => close('deny')}
      onDismiss={later}
      // While running a whole collection, clicking outside by accident must not count as refusing.
      steady={later !== undefined}
      extra={
        <div className={styles.answers}>
          {later && (
            <Button variant="ghost" onClick={later}>
              {t('Later')}
            </Button>
          )}
          <Button data-first-focus onClick={() => close('deny')}>
            {t('Deny')}
          </Button>
          <Button onClick={() => close('always')}>
            {single ? t('Always allow for this request') : t('Always allow for this collection')}
          </Button>
          <Button variant="primary" onClick={() => close('once')}>
            {t('Allow this time')}
          </Button>
        </div>
      }
    >
      {changed && (
        <Banner kind="warn">
          {single
            ? t(
                'This request is always allowed, but the script below is new or was changed outside the app, for example by pulling from Git. Read it before allowing it.',
              )
            : t(
                'This collection is always allowed, but the script below is new or was changed outside the app, for example by pulling from Git. Read it before allowing it.',
              )}
        </Banner>
      )}
      <dl className={styles.facts}>
        <dt>{t('The script wants to')}</dt>
        <dd>{wants}</dd>
        <dt>{t('Located at')}</dt>
        <dd>
          {phase === 'beforeRequest'
            ? t('{place}, before the request', { place })
            : t('{place}, after the response', { place })}
        </dd>
        {request !== place && (
          <>
            <dt>{t('Running')}</dt>
            <dd>{request}</dd>
          </>
        )}
        {!single && (
          <>
            <dt>Collection</dt>
            <dd>{owner}</dd>
          </>
        )}
        {more}
      </dl>
      <details open={isReading} onToggle={({ currentTarget }) => setIsReading(currentTarget.open)}>
        <summary>{t('Show script')}</summary>
        {isReading && (
          <CodeEditor
            label={t('Script§content')}
            value={source}
            language="javascript"
            fit
            className={styles.script}
          />
        )}
      </details>
      <p className={styles.risk}>{risk}</p>
    </Dialog>
  );
}
