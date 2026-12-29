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
    return <EmptyState title={t('Nothing was sent over the network')} />;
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
            label={t('Which side')}
            value={side}
            options={[
              { value: 'received', label: t('Received') },
              { value: 'sent', label: t('Sent') },
            ]}
            onChange={setWanted}
          />
        )}
        <SearchField
          label={t('Search headers')}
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
          {t('Copy all')}
        </Button>
      </div>
      {report.hops.length > 1 && side === 'sent' && (
        <p className={styles.note}>
          {t('This is the last request sent. Earlier ones are under Network.')}
        </p>
      )}
      <PairTable
        pairs={shown}
        menu={
          side === 'received'
            ? (pair) => rowMenu(id, pair, report.response?.headers ?? [])
            : undefined
        }
      />
      <PairTable title={t('Trailers, sent after the body')} pairs={shownTrailers} />
      {!copied.length && <EmptyState title={emptyTitle(query, side)} />}
    </div>
  );
}

function rowMenu(id: string, pair: Pair, received: Pair[]): MenuEntry[] {
  const check = headerCheck(pair, received);
  return [
    {
      label: t('Copy value'),
      icon: Copy,
      onSelect: () => void copyText(pair.value),
    },
    '-',
    check && {
      label: t('Check this value'),
      icon: ListChecks,
      onSelect: () => void addChecks(id, [check]),
    },
    {
      label: t('Check this header is always there'),
      onSelect: () => void addChecks(id, [headerExists(pair)]),
    },
  ];
}

function emptyTitle(query: string, side: Side): string {
  if (query) return t('No matching headers');
  return side === 'sent' ? t('The request has no headers') : t('The server sent no headers');
}

const headersOf = ({ response, hops }: SendReport) => ({
  headers: response?.headers ?? [],
  trailers: response?.trailers ?? [],
  sent: hops.at(-1)?.headers ?? [],
});

/** Not compared with masked values, since a match would reveal their content. */
function matches({ name, value, secret }: Pair, query: string): boolean {
  const wanted = query.trim().toLowerCase();
  return name.toLowerCase().includes(wanted) || (!secret && value.toLowerCase().includes(wanted));
}

async function copyHeaders(pairs: Pair[]): Promise<void> {
  const hasSecret = pairs.some(({ secret }) => secret);
  const lines = pairs.map(({ name, value, secret }) => `${name}: ${secret ? '****' : value}`);
  await copyText(
    lines.join('\n'),
    hasSecret ? t('Copied, with secret values still hidden') : undefined,
  );
}
