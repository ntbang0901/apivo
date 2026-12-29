import clsx from 'clsx';
import { CircleAlert, Info, RotateCw, TriangleAlert } from 'lucide-react';
import type { ReactNode } from 'react';
import type { RunLine } from '@/engine/api';
import { readable } from '@/features/parts/readable';
import { formatNumber, fromEngine, sentence, t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { MethodLabel, StatusBadge } from '@/ui/Labels';
import { LongText } from '@/ui/LongText';
import { ValueTree } from '@/ui/ValueTree';
import styles from './Log.module.css';

const LONG = 600;

/** What this row's scripts printed and sent, in order. */
export function Log({ lines }: { lines: RunLine[] }) {
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable pane has to be reachable by keyboard
    <section className={clsx(styles.log, 'selectable')} aria-label="Console" tabIndex={0}>
      {lines.map((line, index) => (
        <Line key={index} line={line} />
      ))}
    </section>
  );
}

const ICONS = { error: CircleAlert, warn: TriangleAlert, info: Info };

function Line({ line }: { line: RunLine }) {
  switch (line.type) {
    case 'log': {
      const { level, values } = line;
      const Icon = level in ICONS ? ICONS[level as keyof typeof ICONS] : null;
      const name = { error: t('Errors'), warn: t('Warnings'), info: t('Info') }[level as string];
      return (
        <Row tone={level} icon={Icon && <Icon size={13} role="img" aria-label={name} />}>
          {values.flatMap(readable).map((value, index) => (
            <span key={index} className={styles.value}>
              <ValueTree value={value} bare />
            </span>
          ))}
        </Row>
      );
    }
    case 'warning':
      return (
        <Row tone="warn" icon={<TriangleAlert size={13} role="img" aria-label={t('Warnings')} />}>
          <LongText text={sentence(line.text)} limit={LONG} />
        </Row>
      );
    case 'retried':
      return (
        <Row tone="warn" icon={<RotateCw size={13} aria-hidden />}>
          {t('Attempt {count} failed, sending again: {why}', {
            count: line.attempt,
            why: fromEngine(line.problem),
          })}
        </Row>
      );
    case 'more':
      return (
        <Row tone="debug">
          {t('{count} more {count:line was|lines were} not kept', {
            count: formatNumber(line.count),
          })}
        </Row>
      );
    case 'sent':
      return (
        <Row {...(line.error ? { tone: 'error' } : {})}>
          <span className={styles.sent}>
            <MethodLabel method={line.method} />
            <LongText text={line.url} limit={LONG} />
            {line.status !== null && <StatusBadge status={line.status} />}
            {line.error && <span>{sentence(line.error)}</span>}
            {/* Not sent means there is no time to tell, and the leftover number is -0. */}
            {line.elapsed > 0 && <span className={styles.about}>{formatMs(line.elapsed)}</span>}
          </span>
        </Row>
      );
  }
}

function Row({ tone, icon, children }: { tone?: string; icon?: ReactNode; children: ReactNode }) {
  return (
    <div className={clsx(styles.line, tone && styles[tone])}>
      <span className={styles.icon}>{icon}</span>
      <div className={styles.words}>{children}</div>
    </div>
  );
}
