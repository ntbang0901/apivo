import { FolderOpen, MoreHorizontal, PlugZap, RotateCw, X } from 'lucide-react';
import { useEffect, useLayoutEffect, useMemo, useRef } from 'react';
import type { RunItemView, RunRow, SendReport } from '@/engine/api';
import { call } from '@/engine/client';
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

/** Mọi thứ về một dòng: đã gửi gì, nhận gì, test nào hỏng, script in ra gì. */
export function Detail({ tab, loaded, row }: Props) {
  const { entry, items, setup } = loaded;
  const { id: run } = entry;
  const key = reportKey({ type: TYPE, id: tab });
  const item = items[row.item];
  const { value, problem } = useLoaded(`${run} ${row.seq}`, () =>
    call('run.item', { run, seq: row.seq }),
  );
  // Đi từng dòng bằng phím thì dòng trước đứng yên tới khi dòng sau đọc xong, thay vì nháy trắng.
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
          // Dòng trước còn hiện thì nút của nó cũng phải chạy lại đúng dòng đó.
          fixes={rowFixes(tab, loaded, shown.row, shown.view.report)}
        />
      )}
    </section>
  );
}

/** Các mục của khung response, chỉ giữ những mục có gì để xem, và thêm những gì script in ra. */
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

/** Dòng dữ liệu vòng này đã nhận, giá trị bí mật đã được che. */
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
  // Hỏng vì script viết sai thì lỗi cũng nằm ở mục kiểm tra, dù chẳng phép kiểm tra nào chạy.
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
          // Mỗi mục gọi hook riêng, nên danh sách mục khác đi thì phải dựng lại.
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

/** Vì sao dòng này hỏng và làm gì tiếp được. Đã có response thì chỉ còn việc két chặn script. */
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
            <p>{t('The vault is locked, so the script could not get the value it needs.')}</p>
          )}
        </>
      )}
      {/* Nút nằm cùng cột với chữ để xuống dòng được khi khung hẹp. */}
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
