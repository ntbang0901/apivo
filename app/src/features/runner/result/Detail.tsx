import { FolderOpen, MoreHorizontal, PlugZap, RotateCw, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { RunItemView, RunRow, SendReport } from '@/engine/api';
import { call } from '@/engine/client';
import { AskAi } from '@/features/parts/AskAi';
import { askRunRow } from '@/features/parts/agentAsk/actions';
import { barredWords } from '@/features/parts/allowHost';
import { SectionBar } from '@/features/parts/sections';
import { useLoaded } from '@/features/parts/useLoaded';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { type EditorSection, type FixStep, sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useSection } from '@/state/sections';
import { clearReport, reportKey, showReportOf, useSends } from '@/state/send';
import { nodeOf } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { Badge, MethodLabel, StatusBadge } from '@/ui/Labels';
import { LongText } from '@/ui/LongText';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { aimAt, resultList } from '../aim';
import type { Loaded } from '../runs';
import { canRunAgain, runAgain } from '../start';
import { TYPE } from '../tab';
import { outcomeWords } from '../words';
import styles from './Detail.module.css';
import { Log } from './Log';
import { changeLook } from './look';
import { openRequest, rowMenu } from './rowActions';
import { rowFixes } from './rowFixes';

interface Props {
  tab: string;
  loaded: Loaded;
  row: RunRow;
}

/** Everything about one row: what was sent, received, which tests failed, what scripts printed. */
export function Detail({ tab, loaded, row }: Props) {
  const { entry, items, setup } = loaded;
  const { id: run } = entry;
  const key = reportKey({ type: TYPE, id: tab });
  const item = items[row.item];
  const { value, problem } = useLoaded(`${run} ${row.seq}`, () =>
    call('run.item', { run, seq: row.seq }),
  );
  // Stepping through rows by key, the previous one stays until the next is read, instead of flashing blank.
  const last = useRef<{ view: RunItemView; item: string | null; row: RunRow } | null>(null);
  if (value) last.current = { view: value, item: item?.id ?? null, row };
  const shown = problem ? null : last.current;
  useLayoutEffect(() => {
    if (shown) showReportOf(key, shown.item, shown.view.report);
  }, [key, shown]);
  useEffect(() => () => clearReport(key), [key]);
  const isReady = useSends(({ reports }) => reports[key]?.id === shown?.view.report.id);
  const { label, tone } = outcomeWords(row.outcome);
  const { status, elapsed, size, attempt } = row;
  return (
    <section className={styles.detail} aria-label={t('Details of the selected row')}>
      <header className={styles.head}>
        <Badge tone={tone}>{label}</Badge>
        <MethodLabel method={item?.method ?? 'GET'} />
        <h3 className={styles.name} title={item?.path.join(' / ')}>
          {item && <ItemName name={item.name} />}
        </h3>
        <div className={styles.facts}>
          {setup.iterations > 1 && (
            <span>{t('Iteration {number}', { number: row.iteration + 1 })}</span>
          )}
          {attempt > 1 && <span>{t('attempt {count}', { count: attempt })}</span>}
          {status !== null && (
            <>
              <StatusBadge status={status} />
              <span className={styles.time}>{formatMs(elapsed)}</span>
              <span className={styles.size}>{formatBytes(size)}</span>
            </>
          )}
        </div>
        {item && (row.outcome === 'failed' || row.outcome === 'error') && (
          <AskAi
            tooltip={t('Ask an agent why this request failed')}
            onAsk={() => askRunRow(run, entry.name, row.seq, item.name)}
          />
        )}
        {nodeOf(item?.id) && (
          <IconButton
            label={t('Open request')}
            icon={FolderOpen}
            size="sm"
            onClick={() => openRequest(items, row)}
          />
        )}
        {canRunAgain(loaded) && (
          <IconButton
            label={t('Rerun this row')}
            icon={RotateCw}
            size="sm"
            shortcut="R"
            onClick={() => void runAgain(tab, loaded, [row])}
          />
        )}
        <Menu align="end" items={() => rowMenu(tab, loaded, row)}>
          <IconButton label={t('More actions for this row')} icon={MoreHorizontal} size="sm" />
        </Menu>
        <IconButton
          label={t('Back to the summary')}
          icon={X}
          size="sm"
          onClick={() => {
            changeLook(run, { selected: null });
            aimAt(resultList(run));
          }}
        />
      </header>
      {problem && <Banner kind="error">{sentence(problem)}</Banner>}
      {!shown && !problem && <Waiting />}
      {shown && isReady && (
        <Sections
          name={key}
          row={row}
          view={shown.view}
          // While the previous row shows, its button has to rerun that row.
          fixes={rowFixes(tab, loaded, shown.row, shown.view.report)}
        />
      )}
    </section>
  );
}

/** The response pane's sections, keeping only those with something to see, plus what scripts printed. */
function shownSections({ report, lines, data }: RunItemView): EditorSection[] {
  const has: Record<string, boolean> = {
    body: report.response !== null,
    headers: report.hops.length > 0,
    cookies: report.response !== null,
    tests: report.tests.length + report.scriptErrors.length > 0,
    network: report.hops.length > 0,
    visualize: report.visualizer !== null,
  };
  const log: EditorSection[] = [
    {
      id: 'log',
      title: () => 'Console',
      order: 45,
      component: () => <Log lines={lines} />,
      useMark: () => lines.length,
    },
  ];
  const row: EditorSection[] = [
    {
      id: 'row',
      title: () => t('Iteration data'),
      order: 44,
      component: () => <RowData cells={data} />,
    },
  ];
  return [
    ...sectionsFor('responseSections', 'request').filter(({ id }) => has[id] ?? true),
    ...(data.length ? row : []),
    ...(lines.length ? log : []),
  ].toSorted((a, b) => a.order - b.order);
}

/** The data row this iteration received, secret values masked. */
function RowData({ cells }: { cells: RunItemView['data'] }) {
  return (
    <dl className={styles.row}>
      {cells.map(({ name, value }) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd className="selectable">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

interface SectionsProps {
  name: string;
  row: RunRow;
  view: RunItemView;
  fixes: FixStep[];
}

function Sections({ name, row, view, fixes }: SectionsProps) {
  const { report, bodySaved } = view;
  const sections = useMemo(() => shownSections(view), [view]);
  // Failing because of a broken script, the error is also in the test section even though no test ran.
  const checked = report.tests.length + report.scriptErrors.length;
  const first = checked && row.outcome === 'failed' ? 'tests' : (sections[0]?.id ?? '');
  const [wanted, choose] = useSection(TYPE, name, first);
  const current =
    sections.find(({ id }) => id === wanted) ?? sections.find(({ id }) => id === first);
  const isBodyGone = current?.id === 'body' && !bodySaved && Boolean(report.response?.size);
  return (
    <>
      {current && (
        <SectionBar
          // Each section calls its own hook, so a different list of sections has to rebuild.
          key={sections.map(({ id }) => id).join(' ')}
          id={name}
          label={t('Result sections')}
          sections={sections}
          current={current.id}
          onChange={choose}
        />
      )}
      <Problem report={report} fixes={fixes} />
      <div className={styles.content}>
        {!current && (
          <EmptyState
            title={
              report.state === 'skipped'
                ? t('A script skipped this request')
                : t('This request sent nothing')
            }
          />
        )}
        {isBodyGone && (
          <EmptyState icon={PlugZap} title={t("This body wasn't kept")}>
            {t(
              'The run or the History settings said not to keep it, or it went over the size limit. Headers and test results are still here.',
            )}
          </EmptyState>
        )}
        {current && !isBodyGone && (
          <Safe place={`run:${current.id}`} of={report.id}>
            <current.component key={`${current.id} ${report.id}`} id={name} />
          </Safe>
        )}
      </div>
    </>
  );
}

/** Why this row failed and what to do next. With a response, only the vault blocking the script is left. */
function Problem({ report, fixes }: { report: SendReport; fixes: FixStep[] }) {
  const { response, error, barred, tests, lockedScript } = report;
  const failure = response ? null : error;
  if (!failure && !barred.length && !lockedScript) return null;
  return (
    <Banner kind={failure ? 'error' : 'warn'}>
      {failure ? (
        <>
          <LongText text={sentence(failure.message)} limit={400} />
          {failure.hint && <p className={styles.hint}>{sentence(failure.hint)}</p>}
          {tests.length > 0 && (
            <p className={styles.hint}>
              {t('The request was never sent, so any test that needs a response failed with it.')}
            </p>
          )}
        </>
      ) : (
        <>
          {barred.map((one) => (
            <p key={`${one.name} ${one.host}`}>{barredWords(one)}</p>
          ))}
          {lockedScript && (
            <p>{t("The vault is locked, so the script couldn't get the value it needs.")}</p>
          )}
        </>
      )}
      {/* The button shares the column with the text so it can wrap in a narrow pane. */}
      <div className={styles.fixes}>
        {fixes.map(({ label, primary, run }) => (
          <Button key={label} size="sm" variant={primary ? 'primary' : 'default'} onClick={run}>
            {label}
          </Button>
        ))}
      </div>
    </Banner>
  );
}
