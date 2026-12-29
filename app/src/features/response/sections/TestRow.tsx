import clsx from 'clsx';
import type { Ref } from 'react';
import type { ScriptPhase, ScriptProblem, TestView } from '@/engine/api';
import { showChecks } from '@/features/parts/checks';
import { showScript } from '@/features/parts/scriptPlace';
import { fromEngine, t } from '@/i18n';
import { requestOf } from '@/state/send';
import { nodeOf } from '@/state/tree';
import { Banner } from '@/ui/Notice';
import { readAssertion } from './assertion';
import styles from './TestsSection.module.css';

interface RowProps {
  id: string;
  test: TestView;
  /** The state's name, for screen readers. */
  label: string;
  /** The row's place in the whole list, since far rows are not drawn. */
  index: number;
  count: number;
  ref: Ref<HTMLLIElement>;
}

export function TestRow({ id, test, label, index, count, ref }: RowProps) {
  const { state, name, message, owner, ownerId, phase, line, check } = test;
  const compared = message ? readAssertion(message) : null;
  return (
    <li
      ref={ref}
      data-index={index}
      aria-posinset={index + 1}
      aria-setsize={count}
      className={styles.row}
    >
      <span role="img" aria-label={label} className={clsx(styles.state, styles[state])}>
        {label}
      </span>
      <div className={clsx(styles.body, 'selectable')}>
        <div>{name}</div>
        {compared ? (
          <>
            {compared.lead && <div className={styles.lead}>{compared.lead}</div>}
            <dl className={styles.compared}>
              <div>
                <dt>{t('Expected')}</dt>
                <dd>{compared.expected}</dd>
              </div>
              <div>
                <dt>{t('Actual')}</dt>
                <dd>{compared.actual}</dd>
              </div>
            </dl>
          </>
        ) : (
          message && <div className={styles.message}>{fromEngine(message)}</div>
        )}
      </div>
      <Where id={id} owner={owner} ownerId={ownerId} phase={phase} line={line} isCheck={check} />
    </li>
  );
}

export function ScriptError({ id, problem }: { id: string; problem: ScriptProblem }) {
  const { phase, owner, ownerId, name, message, stack, line } = problem;
  return (
    <Banner
      kind="error"
      actions={<Where id={id} owner={owner} ownerId={ownerId} phase={phase} line={line} />}
    >
      <div>
        {phase === 'beforeRequest'
          ? t('The pre-request script of {owner} failed', { owner })
          : t('The post-response script of {owner} failed', { owner })}
      </div>
      <div className={clsx(styles.message, 'selectable')}>
        {name}: {message}
      </div>
      {stack && (
        <details className={styles.stack}>
          <summary>{t('Details')}</summary>
          <pre className="selectable">{stack}</pre>
        </details>
      )}
    </Banner>
  );
}

interface WhereProps {
  id: string;
  owner: string;
  ownerId: string | null;
  phase: ScriptPhase;
  line: number | null;
  /** A test produced by the Checks table. */
  isCheck?: boolean;
}

/** Where a test or error came from. Click to go to the script line, or the Checks table. */
function Where({ id, owner, ownerId, phase, line, isCheck = false }: WhereProps) {
  const request = requestOf(id);
  // A script in a deleted request has nowhere to go.
  const isGone = request !== id && !nodeOf(ownerId) && !nodeOf(request);
  if (ownerId === null || isGone) return <span className={styles.owner}>{owner}</span>;
  if (isCheck) {
    return (
      <button
        type="button"
        className={styles.link}
        onClick={() => showChecks(nodeOf(ownerId)?.id ?? request)}
      >
        {t('{owner}, Checks table', { owner })}
      </button>
    );
  }
  return (
    <button
      type="button"
      className={styles.link}
      onClick={() => showScript(request, { owner: ownerId, phase, line })}
    >
      {line ? t('{owner}, line {line}', { owner, line }) : owner}
    </button>
  );
}
