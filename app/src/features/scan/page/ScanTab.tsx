import { History, ScanSearch, ShieldAlert, ShieldCheck, Square, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ScanMode, ScanReport, ScanValue } from '@/engine/api';
import { call } from '@/engine/client';
import { momentOf, useToday } from '@/features/parts/days';
import { attempt } from '@/features/parts/items';
import { ShowMore, useFirst } from '@/features/parts/ShowMore';
import { Waiting } from '@/features/parts/Waiting';
import { t } from '@/i18n';
import { useTabs } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { BusyLine } from '@/ui/Spinner';
import { SearchField } from '@/ui/TextField';
import { Checkbox, Segmented } from '@/ui/Toggle';
import { useScan } from '../state';
import { keepValues } from './handle';
import { managePatterns } from './PatternsDialog';
import { type Filter, needsAction, shownValues } from './rows';
import styles from './ScanTab.module.css';
import {
  nameOfWorkspace,
  readReport,
  runScan,
  searchHistory,
  stopScan,
  useScanPage,
} from './state';
import { actionsFor, ValueRow } from './ValueRow';

export function ScanLabel() {
  return (
    <>
      <ShieldAlert size={14} aria-hidden />
      <span>{t('Exposed secrets')}</span>
    </>
  );
}

export function ScanTab() {
  const report = useScanPage((page) => page.report);
  const problem = useScanPage((page) => page.problem);
  const isShown = useTabs(({ active }) => active?.type === 'scan');
  // Files may change after leaving, so each return reads again.
  useEffect(() => {
    if (isShown) void readReport();
  }, [isShown]);
  if (report) return <Page report={report} />;
  if (!problem) return <Waiting />;
  return (
    <EmptyState
      title={t("Couldn't read the scan results")}
      actions={<Button onClick={() => void readReport()}>{t('Try again')}</Button>}
    >
      <span className="selectable">{problem}</span>
    </EmptyState>
  );
}

function ModeSelect() {
  const settings = useScan((scan) => scan.settings);
  if (!settings) return null;
  const set = (mode: ScanMode) =>
    attempt(t("Couldn't make the change"), async () => {
      useScan.setState({ settings: await call('scan.setMode', { mode }) });
    });
  return (
    <div className={styles.mode}>
      <span>{t('On save in this workspace')}</span>
      <Select
        label={t('On save in this workspace')}
        size="sm"
        value={settings.mode}
        options={[
          {
            value: 'auto',
            label: t('Remind when files go to Git'),
            description: settings.inGit
              ? t('This workspace is in Git.')
              : t('This workspace is not in Git, so nothing is reported.'),
          },
          { value: 'warn', label: t('Always remind'), description: t('Files are still saved.') },
          {
            value: 'block',
            label: t('Block until resolved'),
            description: t('Nothing is written to the file until resolved.'),
          },
          { value: 'off', label: t("Don't remind") },
        ]}
        onChange={(mode) => void set(mode)}
      />
    </div>
  );
}

function RunBar() {
  const job = useScanPage((page) => page.job);
  const progress = useScanPage((page) => page.progress);
  const isHistory = useScanPage((page) => page.isHistory);
  const name = progress ? nameOfWorkspace(progress.workspace) : '';
  if (!job) {
    return (
      <>
        <Button size="sm" variant="primary" icon={ScanSearch} onClick={() => void runScan()}>
          {t('Scan every workspace')}
        </Button>
        <Button size="sm" icon={History} onClick={() => void searchHistory()}>
          {t('Search Git history')}
        </Button>
      </>
    );
  }
  return (
    <>
      <Button size="sm" icon={Square} onClick={() => void stopScan()}>
        {t('Stop scan')}
      </Button>
      <BusyLine size={13} className={styles.running}>
        {!progress
          ? t('Scanning…')
          : isHistory
            ? t('Reading history of {name}: {done}/{total} versions', {
                name,
                done: progress.done,
                total: progress.total,
              })
            : t('Scanning {name} ({done}/{total})', {
                name,
                done: progress.done + 1,
                total: progress.total,
              })}
      </BusyLine>
    </>
  );
}

function LastScan({ report }: { report: ScanReport }) {
  const now = useToday();
  const scanned = report.workspaces.filter(({ at }) => at !== null);
  if (!scanned.length) return null;
  const at = Math.max(...scanned.map((one) => one.at ?? 0));
  const items = scanned.reduce((sum, one) => sum + one.items, 0);
  const missed = report.workspaces.length - scanned.length;
  return (
    <span className={styles.last}>
      {t('Last scan {time}: {items} items in {count} {count:workspace|workspaces}.', {
        time: momentOf(at, now),
        items,
        count: scanned.length,
      })}
      {missed > 0 && (
        <> {t('{count} {count:workspace|workspaces} not scanned yet.', { count: missed })}</>
      )}
    </span>
  );
}

function Page({ report }: { report: ScanReport }) {
  const failed = useScanPage((page) => page.failed);
  const isKeeping = useScanPage((page) => page.isKeeping);
  const [filter, setFilter] = useState<Filter>('open');
  const [query, setQuery] = useState('');
  const [picked, setPicked] = useState<ReadonlySet<string>>(new Set());
  const names = (value: ScanValue) =>
    report.workspaces
      .filter(({ id }) => value.workspaces.includes(id))
      .map(({ name }) => name)
      .join(', ');
  const shown = shownValues(report.values, { filter, query, names });
  // A row filtered off screen is not handled along.
  const chosen = shown.filter(({ key }) => picked.has(key));
  const open = report.values.filter(needsAction).length;
  const { first, left, showMore } = useFirst(shown, 100);
  const pick = (key: string, on: boolean) => {
    const next = new Set(picked);
    if (on) next.add(key);
    else next.delete(key);
    setPicked(next);
  };
  return (
    <div className={styles.tab}>
      <div className={styles.toolbar}>
        <RunBar />
        <LastScan report={report} />
        <span className={styles.space} />
        <Button size="sm" variant="ghost" onClick={() => void managePatterns(report.workspaces)}>
          {t('Custom patterns…')}
        </Button>
        <ModeSelect />
      </div>
      {failed.length > 0 && (
        <Banner kind="warn">
          {t('The last scan was incomplete:')}
          {failed.map((line) => (
            <div key={line} className="selectable">
              {line}
            </div>
          ))}
        </Banner>
      )}
      {report.values.length > 0 && (
        <div className={styles.toolbar}>
          <Checkbox
            label={t('Select all')}
            hideLabel
            checked={shown.length > 0 && chosen.length === shown.length}
            indeterminate={chosen.length > 0 && chosen.length < shown.length}
            disabled={!shown.length}
            onChange={(on) => setPicked(new Set(on ? shown.map(({ key }) => key) : []))}
          />
          <Segmented
            label={t('Filter results')}
            value={filter}
            options={[
              { value: 'open', label: t('To resolve ({count})', { count: open }) },
              { value: 'handled', label: t('Resolved') },
              { value: 'all', label: t('All') },
            ]}
            onChange={setFilter}
          />
          <SearchField
            label={t('Search results')}
            value={query}
            onChange={setQuery}
            className={styles.search}
          />
          <span className={styles.space} />
          {chosen.length > 0 && (
            <>
              <span className={styles.last}>{t('{count} selected', { count: chosen.length })}</span>
              <Button
                size="sm"
                busy={isKeeping}
                onClick={() => void keepValues(chosen.filter(({ places }) => places > 0))}
              >
                {t('Move to a secret variable')}
              </Button>
              <Menu items={actionsFor(chosen)}>
                <Button size="sm">{t('Mark…')}</Button>
              </Menu>
              <IconButton
                label={t('Clear selection')}
                icon={X}
                size="sm"
                onClick={() => setPicked(new Set())}
              />
            </>
          )}
        </div>
      )}
      {shown.length > 0 ? (
        <ul className={styles.list} aria-label={t('Exposed secrets')}>
          {first.map((value) => (
            <ValueRow
              key={value.key}
              value={value}
              workspaces={names(value)}
              picked={picked.has(value.key)}
              onPick={(on) => pick(value.key, on)}
            />
          ))}
          {left > 0 && (
            <li className={styles.more}>
              <ShowMore left={left} onClick={showMore} />
            </li>
          )}
        </ul>
      ) : (
        <Nothing
          report={report}
          onShowAll={() => {
            setFilter('all');
            setQuery('');
          }}
        />
      )}
    </div>
  );
}

function Nothing({ report, onShowAll }: { report: ScanReport; onShowAll: () => void }) {
  const isRunning = useScanPage((page) => page.job !== null);
  const hasScanned = report.workspaces.some(({ at }) => at !== null);
  if (report.values.length) {
    return (
      <EmptyState
        icon={ShieldCheck}
        title={t('Nothing under this filter')}
        actions={<Button onClick={onShowAll}>{t('Show all')}</Button>}
      />
    );
  }
  if (!hasScanned) {
    return (
      <EmptyState icon={ScanSearch} title={isRunning ? t('Scanning…') : t('Never scanned')}>
        {t(
          'Scan to find passwords, tokens and keys written in plain text in every workspace on this machine. Results keep only hashes and masked copies.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState icon={ShieldCheck} title={t('No plain-text secrets found')}>
      {t(
        'Values kept in secret variables and the vault are not in files, so they do not show here.',
      )}
    </EmptyState>
  );
}
