import { ArrowUpRight } from 'lucide-react';
import type { ReactNode } from 'react';
import type { RunCertificate, RunComparison, RunRow, RunSummary } from '@/engine/api';
import { momentOf, useToday } from '@/features/parts/days';
import { formatDate, formatNumber, t } from '@/i18n';
import { formatBytes, formatMs } from '@/i18n/units';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { MethodLabel } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import type { Loaded } from '../runs';
import { problemText, sourceName } from '../words';
import { changeLook, select, useLook } from './look';
import styles from './Overview.module.css';
import { TimeChart } from './TimeChart';

/** Trang tổng kết, hiện khi chưa chọn dòng nào. */
export function Overview({ loaded }: { loaded: Loaded }) {
  const { entry, summary } = loaded;
  const { comparison } = useLook(entry.id);
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: khung cuộn được thì bàn phím phải tới được
    <section className={styles.page} aria-label={t('Tổng kết')} tabIndex={0}>
      {comparison && <Compared loaded={loaded} comparison={comparison} />}
      {summary?.certificates.length ? <Certificates list={summary.certificates} /> : null}
      {summary?.problems.length ? <Problems loaded={loaded} summary={summary} /> : null}
      {summary?.times && <Times summary={summary} />}
      {summary?.slowest.length ? <Slowest loaded={loaded} seqs={summary.slowest} /> : null}
      <Facts loaded={loaded} />
    </section>
  );
}

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.block}>
      <h3 className={styles.title}>{title}</h3>
      {children}
    </section>
  );
}

function Compared({ loaded, comparison }: { loaded: Loaded; comparison: RunComparison }) {
  const today = useToday();
  const { other, broken, fixed, slower } = comparison;
  const { entry, items } = loaded;
  const show = (filter: 'broken' | 'fixed') => changeLook(entry.id, { filter, query: '' });
  const isSame = !broken.length && !fixed.length && !slower.length;
  return (
    <Block title={t('So với lần {when}', { when: momentOf(other.at, today) })}>
      {isSame && (
        <p className={styles.quiet}>{t('Không có gì khác: vẫn những dòng đó đạt và hỏng.')}</p>
      )}
      {(broken.length > 0 || fixed.length > 0) && (
        <div className={styles.changes}>
          {broken.length > 0 && (
            <Button size="sm" onClick={() => show('broken')}>
              <span className={styles.worse}>
                {t('{count} dòng mới hỏng', { count: formatNumber(broken.length) })}
              </span>
            </Button>
          )}
          {fixed.length > 0 && (
            <Button size="sm" onClick={() => show('fixed')}>
              <span className={styles.better}>
                {t('{count} dòng mới hết hỏng', { count: formatNumber(fixed.length) })}
              </span>
            </Button>
          )}
        </div>
      )}
      {slower.length > 0 && (
        <ul className={styles.list} aria-label={t('Chậm đi nhiều')}>
          {slower.slice(0, 5).map(({ item, before, now }) => (
            <li key={item} className={styles.slower}>
              <ArrowUpRight size={13} aria-hidden className={styles.worse} />
              <span className={styles.name}>{items[item]?.name}</span>
              <span className={styles.number}>
                {t('chậm đi, {before} thành {now}', {
                  before: formatMs(before),
                  now: formatMs(now),
                })}
              </span>
            </li>
          ))}
        </ul>
      )}
    </Block>
  );
}

const dayOf = (at: number) => formatDate(at, { dateStyle: 'medium' });

function Certificates({ list }: { list: RunCertificate[] }) {
  return (
    <Block title={t('Chứng chỉ của server')}>
      {list.map(({ host, subject, validTo, expired }) => (
        <Banner key={`${host} ${subject}`} kind={expired ? 'error' : 'warn'}>
          {expired
            ? t('{host}: hết hạn từ {date}', { host, date: dayOf(validTo) })
            : t('{host}: hết hạn ngày {date}', { host, date: dayOf(validTo) })}
        </Banner>
      ))}
    </Block>
  );
}

function Problems({ loaded, summary }: { loaded: Loaded; summary: RunSummary }) {
  const { entry, rows, items } = loaded;
  return (
    <Block title={t('Lỗi giống nhau gom làm một')}>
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
                <span className={styles.where}>{row && items[row.item]?.name}</span>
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
    [t('Nhanh nhất'), min],
    [t('Trung bình'), average],
    [t('Trung vị'), median],
    ['P90', p90],
    ['P95', p95],
    ['P99', p99],
    [t('Chậm nhất'), max],
  ];
  return (
    <Block title={t('Thời gian trả lời')}>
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
    <Block title={t('Chậm nhất§danh sách')}>
      <ul className={styles.list}>
        {rows.map((row) => (
          <li key={row.seq}>
            <button type="button" className={styles.slow} onClick={() => select(entry.id, row)}>
              <MethodLabel method={items[row.item]?.method ?? 'GET'} short column />
              <span className={styles.name}>{items[row.item]?.name}</span>
              {setup.iterations > 1 && (
                <span className={styles.where}>
                  {t('Vòng {number}', { number: row.iteration + 1 })}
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
  const { counts, source, environmentName } = entry;
  const facts: [string, string | false][] = [
    [t('Môi trường'), environmentName || t('Không dùng')],
    [t('Số vòng'), formatNumber(iterations)],
    [t('File dữ liệu'), config.data || false],
    [t('Cách chạy'), config.name || false],
    [t('Số vòng chạy cùng lúc'), config.threads > 1 && formatNumber(config.threads)],
    [t('Nhãn'), config.tags.join(', ') || false],
    [t('Bỏ qua nhãn'), config.skipTags.join(', ') || false],
    [t('Chỉ chạy lại'), only.length > 0 && t('{count} dòng', { count: only.length })],
    [
      t('Phép kiểm tra'),
      counts.tests > 0 &&
        t('{passed} trong {total} đạt', {
          passed: formatNumber(counts.tests - counts.testsFailed),
          total: formatNumber(counts.tests),
        }),
    ],
    [t('Đã nhận'), summary !== null && formatBytes(summary.received)],
    [
      t('Body không giữ lại'),
      Boolean(summary?.bodiesDropped) &&
        t('{count} cái, vì quá lớn', { count: formatNumber(summary?.bodiesDropped ?? 0) }),
    ],
    [t('Nguồn'), source !== 'app' && sourceName(source)],
  ];
  return (
    <Block title={t('Lần chạy này')}>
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
