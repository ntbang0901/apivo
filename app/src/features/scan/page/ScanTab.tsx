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
import { Spinner } from '@/ui/Spinner';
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
      <span>{t('Bí mật bị lộ')}</span>
    </>
  );
}

export function ScanTab() {
  const report = useScanPage((page) => page.report);
  const problem = useScanPage((page) => page.problem);
  const isShown = useTabs(({ active }) => active?.type === 'scan');
  // File đổi từ lúc rời đi, nên mỗi lần quay lại đọc lại.
  useEffect(() => {
    if (isShown) void readReport();
  }, [isShown]);
  if (report) return <Page report={report} />;
  if (!problem) return <Waiting />;
  return (
    <EmptyState
      title={t('Chưa đọc được kết quả quét')}
      actions={<Button onClick={() => void readReport()}>{t('Thử lại')}</Button>}
    >
      <span className="selectable">{problem}</span>
    </EmptyState>
  );
}

function ModeSelect() {
  const settings = useScan((scan) => scan.settings);
  if (!settings) return null;
  const set = (mode: ScanMode) =>
    attempt(t('Chưa đổi được'), async () => {
      useScan.setState({ settings: await call('scan.setMode', { mode }) });
    });
  return (
    <div className={styles.mode}>
      <span>{t('Khi lưu workspace này')}</span>
      <Select
        label={t('Khi lưu workspace này')}
        size="sm"
        value={settings.mode}
        options={[
          {
            value: 'auto',
            label: t('Nhắc khi file vào Git'),
            description: settings.inGit
              ? t('Workspace này đang nằm trong Git.')
              : t('Workspace này chưa nằm trong Git, nên đang không nhắc.'),
          },
          { value: 'warn', label: t('Luôn nhắc'), description: t('File vẫn được lưu.') },
          {
            value: 'block',
            label: t('Chặn cho tới khi xử lý'),
            description: t('Chưa xử lý thì không ghi vào file.'),
          },
          { value: 'off', label: t('Không nhắc') },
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
          {t('Quét mọi workspace')}
        </Button>
        <Button size="sm" icon={History} onClick={() => void searchHistory()}>
          {t('Tìm trong lịch sử Git')}
        </Button>
      </>
    );
  }
  return (
    <>
      <Button size="sm" icon={Square} onClick={() => void stopScan()}>
        {t('Dừng quét')}
      </Button>
      <span className={styles.running} role="status">
        <Spinner size={13} />
        {!progress
          ? t('Đang quét…')
          : isHistory
            ? t('Đang xem lịch sử {name}: {done}/{total} bản', {
                name,
                done: progress.done,
                total: progress.total,
              })
            : t('Đang quét {name} ({done}/{total})', {
                name,
                done: progress.done + 1,
                total: progress.total,
              })}
      </span>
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
      {t('Quét lần cuối {time}: {items} phần tử trong {count} workspace.', {
        time: momentOf(at, now),
        items,
        count: scanned.length,
      })}
      {missed > 0 && <> {t('{count} workspace chưa quét.', { count: missed })}</>}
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
  // Dòng bị lọc khỏi màn hình thì không được xử lý theo.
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
          {t('Mẫu riêng…')}
        </Button>
        <ModeSelect />
      </div>
      {failed.length > 0 && (
        <Banner kind="warn">
          {t('Lần quét vừa rồi chưa trọn vẹn:')}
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
            label={t('Chọn tất cả')}
            hideLabel
            checked={shown.length > 0 && chosen.length === shown.length}
            indeterminate={chosen.length > 0 && chosen.length < shown.length}
            disabled={!shown.length}
            onChange={(on) => setPicked(new Set(on ? shown.map(({ key }) => key) : []))}
          />
          <Segmented
            label={t('Lọc kết quả')}
            value={filter}
            options={[
              { value: 'open', label: t('Cần xử lý ({count})', { count: open }) },
              { value: 'handled', label: t('Đã xử lý') },
              { value: 'all', label: t('Tất cả') },
            ]}
            onChange={setFilter}
          />
          <SearchField
            label={t('Tìm trong kết quả')}
            value={query}
            onChange={setQuery}
            className={styles.search}
          />
          <span className={styles.space} />
          {chosen.length > 0 && (
            <>
              <span className={styles.last}>
                {t('Đang chọn {count}', { count: chosen.length })}
              </span>
              <Button
                size="sm"
                busy={isKeeping}
                onClick={() => void keepValues(chosen.filter(({ places }) => places > 0))}
              >
                {t('Cất vào biến bí mật')}
              </Button>
              <Menu items={actionsFor(chosen)}>
                <Button size="sm">{t('Đánh dấu…')}</Button>
              </Menu>
              <IconButton
                label={t('Bỏ chọn')}
                icon={X}
                size="sm"
                onClick={() => setPicked(new Set())}
              />
            </>
          )}
        </div>
      )}
      {shown.length > 0 ? (
        <ul className={styles.list} aria-label={t('Bí mật bị lộ')}>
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
        title={t('Không có giá trị nào ở mục này')}
        actions={<Button onClick={onShowAll}>{t('Xem tất cả')}</Button>}
      />
    );
  }
  if (!hasScanned) {
    return (
      <EmptyState icon={ScanSearch} title={isRunning ? t('Đang quét…') : t('Chưa quét lần nào')}>
        {t(
          'Quét để tìm mật khẩu, token và khóa nằm trần trong mọi workspace trên máy này. Kết quả chỉ giữ mã băm và bản đã che.',
        )}
      </EmptyState>
    );
  }
  return (
    <EmptyState icon={ShieldCheck} title={t('Không thấy bí mật nào viết thẳng')}>
      {t('Giá trị cất trong biến bí mật và két không nằm trong file, nên không hiện ở đây.')}
    </EmptyState>
  );
}
