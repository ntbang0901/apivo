import type { RunCertificate, RunRow, RunSummary } from '@/engine/api';
import { AskAi } from '@/features/parts/AskAi';
import { askRun } from '@/features/parts/agentAsk/actions';
import { formatDate, formatNumber, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { nameOf, nodeOf, useTree } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import type { Loaded } from '../runs';
import { badOf, problemText, sourceName } from '../words';
import { Block } from './Block';
import { Compared } from './Compared';
import { select, useLook } from './look';
import styles from './Overview.module.css';
import { TimeChart } from './TimeChart';

/** The summary page, shown while no row is selected. */
export function Overview({ loaded }: { loaded: Loaded }) {
  const { entry, summary } = loaded;
  const { comparison } = useLook(entry.id);
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable pane has to be reachable by keyboard
    <section className={styles.page} aria-label={t('Summary§run')} tabIndex={0}>
      <AskFailures loaded={loaded} />
      {comparison && <Compared loaded={loaded} comparison={comparison} />}
      {summary?.certificates.length ? <Certificates list={summary.certificates} /> : null}
      {summary?.problems.length ? <Problems loaded={loaded} summary={summary} /> : null}
      {summary?.times && <Times summary={summary} />}
      {summary?.slowest.length ? <Slowest loaded={loaded} seqs={summary.slowest} /> : null}
      <Facts loaded={loaded} />
    </section>
  );
}

function AskFailures({ loaded: { entry } }: { loaded: Loaded }) {
  const count = badOf(entry.counts);
  if (!count || entry.state === 'running') return null;
  return (
    <div className={styles.ask}>
      <AskAi
        label={t('Ask AI about {count} {count:failure|failures}', { count })}
        tooltip={t('Ask an agent why they failed')}
        onAsk={() => askRun(entry.id, entry.name)}
      />
    </div>
  );
}

const dayOf = (at: number) => formatDate(at, { dateStyle: 'medium' });

function Certificates({ list }: { list: RunCertificate[] }) {
  return (
    <Block title={t('Server certificates')}>
      {list.map(({ host, subject, validTo, expired }) => (
        <Banner key={`${host} ${subject}`} kind={expired ? 'error' : 'warn'}>
          {expired
            ? t('{host}: expired on {date}', { host, date: dayOf(validTo) })
            : t('{host}: expires on {date}', { host, date: dayOf(validTo) })}
        </Banner>
      ))}
    </Block>
  );
}

function Problems({ loaded, summary }: { loaded: Loaded; summary: RunSummary }) {
  const { entry, rows, items } = loaded;
  return (
    <Block title={t('Problems, grouped')}>
      <ul className={styles.list}>
        {summary.problems.map(({ text, count, first }) => {
          const row = rows[first];
          return (
            <li key={first}>
              <button
                type="button"
                className={styles.problem}
                onClick={() => row && select(entry.id, row)}
              >
                <span className={styles.count}>{formatNumber(count)}</span>
                <span className={styles.text}>
                  {row ? problemText({ outcome: row.outcome, problem: text }) : text}
                </span>
                <span className={styles.where}>{row && namedOr(items[row.item]?.name)}</span>
              </button>
            </li>
          );
        })}
      </ul>
    </Block>
  );
}

function Times({ summary: { times, buckets } }: { summary: RunSummary }) {
  if (!times) return null;
  const { min, average, median, p90, p95, p99, max } = times;
  const facts: [string, number][] = [
    [t('Fastest'), min],
    [t('Average'), average],
    [t('Median'), median],
    ['P90', p90],
    ['P95', p95],
    ['P99', p99],
    [t('Slowest'), max],
  ];
  return (
    <Block title={t('Response time')}>
      <TimeChart buckets={buckets} />
      <dl className={styles.times}>
        {facts.map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{formatMs(value)}</dd>
          </div>
        ))}
      </dl>
    </Block>
  );
}

function Slowest({ loaded, seqs }: { loaded: Loaded; seqs: number[] }) {
  const { entry, items, setup } = loaded;
  const rows = seqs.flatMap((seq): RunRow[] => {
    const row = loaded.rows[seq];
    return row ? [row] : [];
  });
  const longest = rows[0]?.elapsed || 1;
  return (
    <Block title={t('Slowest requests')}>
      <ul className={styles.list}>
        {rows.map((row) => (
          <li key={row.seq}>
            <button type="button" className={styles.slow} onClick={() => select(entry.id, row)}>
              <MethodLabel method={items[row.item]?.method ?? 'GET'} short column />
              <span className={styles.name}>{namedOr(items[row.item]?.name)}</span>
              {setup.iterations > 1 && (
                <span className={styles.where}>
                  {t('Iteration {number}', { number: row.iteration + 1 })}
                </span>
              )}
              <span className={styles.track} aria-hidden>
                <span style={{ width: `${(row.elapsed / longest) * 100}%` }} />
              </span>
              <span className={styles.number}>{formatMs(row.elapsed)}</span>
            </button>
          </li>
        ))}
      </ul>
    </Block>
  );
}

function Facts({ loaded: { entry, setup, summary } }: { loaded: Loaded }) {
  useTree((state) => state.nodes);
  const { config, iterations, only } = setup;
  const dataset = nodeOf(config.rows?.dataset);
  const { counts, source, environmentName } = entry;
  const facts: [string, string | false][] = [
    [t('Environment'), environmentName || t('Not used')],
    [t('Iterations'), formatNumber(iterations)],
    [t('Data file'), config.data || false],
    ['Dataset', config.rows ? (dataset ? nameOf(dataset) : t('Was deleted')) : false],
    [t('Run configuration'), config.name || false],
    [t('Iterations at the same time'), config.threads > 1 && formatNumber(config.threads)],
    [t('Tags'), config.tags.join(', ') || false],
    [t('Skip tags'), config.skipTags.join(', ') || false],
    [t('Reran only'), only.length > 0 && t('{count} {count:row|rows}', { count: only.length })],
    [
      t('Tests'),
      counts.tests > 0 &&
        t('{passed} of {total} passed', {
          passed: formatNumber(counts.tests - counts.testsFailed),
          total: formatNumber(counts.tests),
        }),
    ],
    [t('Received'), summary !== null && formatBytes(summary.received)],
    [
      t('Bodies not kept'),
      Boolean(summary?.bodiesDropped) &&
        t('{count}, over the size limit', {
          count: formatNumber(summary?.bodiesDropped ?? 0),
        }),
    ],
    [t('Source'), source !== 'app' && sourceName(source)],
  ];
  return (
    <Block title={t('This run')}>
      <dl className={styles.facts}>
        {facts.map(
          ([name, value]) =>
            value !== false && (
              <div key={name}>
                <dt>{name}</dt>
                <dd className="selectable">{value}</dd>
              </div>
            ),
        )}
      </dl>
    </Block>
  );
}
