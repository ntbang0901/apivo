import { Search } from 'lucide-react';
import { useState } from 'react';
import type { FoundPlace, OtherApp } from '@/engine/api';
import { call } from '@/engine/client';
import { momentOf, useToday } from '@/features/parts/days';
import { useLoaded, useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import styles from './FindHere.module.css';
import { together } from './folders';
import { addSources } from './state';

const WHERE: Record<OtherApp, () => string> = {
  insomnia: () => t('Nothing is read until you click, and only in:'),
  thunderClient: () =>
    t(
      'Nothing is read until you click: your VS Code settings, to see whether you moved the data, then the folders below.',
    ),
  bruno: () =>
    t(
      'Nothing is read until you click: the folder below, then the collection folders Bruno has opened.',
    ),
};

/** Looks for data other apps keep on this machine. Reads only when pressed, and says beforehand where. */
export function FindHere({ app, name }: { app: OtherApp; name: string }) {
  const [round, setRound] = useState(0);
  const where = useLoaded(app, () => call('import.find', { app, look: false }));
  const found = useRefreshed(round ? `${app} ${round}` : null, () =>
    call('import.find', { app, look: true }),
  );
  return (
    <div className={styles.find}>
      <Button
        size="sm"
        icon={Search}
        aria-label={t('Look on this machine: {name}', { name })}
        onClick={() => setRound(round + 1)}
      >
        {t('Look on this machine')}
      </Button>
      <p className={styles.where}>{WHERE[app]()}</p>
      <ul className={styles.folders}>
        {together(where.value?.searched ?? []).map((folder) => (
          <li key={folder}>
            <code>{folder}</code>
          </li>
        ))}
      </ul>
      {found.isSlow && (
        <div className={styles.wait} role="status">
          <Spinner instant />
          {t('Searching…')}
        </div>
      )}
      {found.problem && <Banner kind="error">{found.problem}</Banner>}
      {found.value &&
        (found.value.places.length ? (
          <ul className={styles.places}>
            {found.value.places.map((place) => (
              <Place key={place.path} place={place} />
            ))}
          </ul>
        ) : (
          <Banner>{t('No {name} data in the folders above.', { name })}</Banner>
        ))}
    </div>
  );
}

function Place({ place }: { place: FoundPlace }) {
  const now = useToday();
  const { path, shown, requests, modified } = place;
  const facts = [
    requests === null ? null : t('{count} {count:request|requests}', { count: requests }),
    modified === null ? null : t('Changed {when}', { when: momentOf(modified, now) }),
  ];
  return (
    <li className={styles.place}>
      <span className={styles.path}>{shown}</span>
      <span className={styles.facts}>{facts.filter(Boolean).join(' · ')}</span>
      <Button
        size="sm"
        aria-label={t('Preview {path}', { path: shown })}
        onClick={() => void addSources([{ type: 'path', path }])}
      >
        {t('Preview')}
      </Button>
    </li>
  );
}
