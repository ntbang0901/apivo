import { Copy, ListChecks } from 'lucide-react';
import type { Pair, SendReport } from '@/engine/api';
import { addChecks, headerCheck, headerExists } from '@/features/parts/checks';
import { PairTable } from '@/features/parts/PairTable';
import { t } from '@/i18n';
import { useHeld, useHeldScroll } from '@/state/held';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import type { MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import styles from './sections.module.css';

type Side = 'received' | 'sent';

export function HeadersSection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  const [wanted, setWanted] = useHeld<Side>(`headers side ${id}`, 'received');
  const [query, setQuery] = useHeld(`headers query ${id}`, '');
  const scroll = useHeldScroll(`headers ${id}`);
  if (!report?.hops.length) {
    return <EmptyState title={t('Chưa có gì được gửi qua mạng')} />;
  }
  const { headers, trailers, sent } = headersOf(report);
  const side = report.response ? wanted : 'sent';
  const matching = (pairs: Pair[]) => pairs.filter((pair) => matches(pair, query));
  const shown = matching(side === 'sent' ? sent : headers);
  const shownTrailers = side === 'sent' ? [] : matching(trailers);
  const copied = [...shown, ...shownTrailers];
  return (
    <div ref={scroll} className={styles.page}>
      <div className={styles.tools}>
        {report.response && (
          <Segmented
            label={t('Header của bên nào')}
            value={side}
            options={[
              { value: 'received', label: t('Đã nhận') },
              { value: 'sent', label: t('Đã gửi') },
            ]}
            onChange={setWanted}
          />
        )}
        <SearchField
          label={t('Tìm header')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
        <Button
          size="sm"
          icon={Copy}
          disabled={!copied.length}
          onClick={() => void copyHeaders(copied)}
        >
          {t('Chép tất cả')}
        </Button>
      </div>
      {report.hops.length > 1 && side === 'sent' && (
        <p className={styles.note}>{t('Đây là lượt gửi cuối. Các lượt trước nằm ở mục Mạng.')}</p>
      )}
      <PairTable
        pairs={shown}
        menu={
          side === 'received'
            ? (pair) => rowMenu(id, pair, report.response?.headers ?? [])
            : undefined
        }
      />
      <PairTable title={t('Trailer, đến sau body')} pairs={shownTrailers} />
      {!copied.length && <EmptyState title={emptyTitle(query, side)} />}
    </div>
  );
}

function rowMenu(id: string, pair: Pair, received: Pair[]): MenuEntry[] {
  const check = headerCheck(pair, received);
  return [
    {
      label: t('Chép giá trị'),
      icon: Copy,
      onSelect: () => void copyText(pair.value),
    },
    '-',
    check && {
      label: t('Kiểm tra giá trị này'),
      icon: ListChecks,
      onSelect: () => void addChecks(id, [check]),
    },
    {
      label: t('Kiểm tra header này luôn có'),
      onSelect: () => void addChecks(id, [headerExists(pair)]),
    },
  ];
}

function emptyTitle(query: string, side: Side): string {
  if (query) return t('Không có header nào khớp');
  return side === 'sent' ? t('Request không có header nào') : t('Server không gửi header nào');
}

const headersOf = ({ response, hops }: SendReport) => ({
  headers: response?.headers ?? [],
  trailers: response?.trailers ?? [],
  sent: hops.at(-1)?.headers ?? [],
});

/** Không so với giá trị đang che, vì tìm trúng là lộ ra nó có gì. */
function matches({ name, value, secret }: Pair, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  return name.toLowerCase().includes(wanted) || (!secret && value.toLowerCase().includes(wanted));
}

async function copyHeaders(pairs: Pair[]): Promise<void> {
  const hasSecret = pairs.some(({ secret }) => secret);
  const lines = pairs.map(({ name, value, secret }) => `${name}: ${secret ? '****' : value}`);
  await copyText(
    lines.join('\n'),
    hasSecret ? t('Đã sao chép, giá trị bí mật vẫn được che') : undefined,
  );
}
