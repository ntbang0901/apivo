import { useId, useMemo, useState } from 'react';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { score } from '@/search/match';
import { activeEnvironment } from '@/state/variables';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { StatusBadge } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import styles from './PickSpot.module.css';
import { likeliest, type Spot, spotsOf } from './samples';

interface Options {
  title: string;
  /** The sign-in request is really sent to get a sample response. */
  request: string;
  /** Only takes values in the body. */
  bodyOnly?: boolean;
}

/** Sends the sign-in request once, then lets the user click the value to take. */
export const pickSpot = (options: Options): Promise<Spot | undefined> =>
  openDialog<Spot>((close) => <PickSpot {...options} close={close} />);

const same = (a: Spot | undefined, b: Spot) => a?.source === b.source && a.path === b.path;
const SHOWN = 200;

function PickSpot({
  title,
  request,
  bodyOnly = false,
  close,
}: Options & { close: (spot?: Spot) => void }) {
  const [round, setRound] = useState(0);
  const [query, setQuery] = useState('');
  const [picked, setPicked] = useState<Spot>();
  const group = useId();
  const { value: sample, problem } = useLoaded(`${request} ${round}`, () => {
    const environment = activeEnvironment();
    return call('login.sample', { request, ...(environment ? { environment } : {}) });
  });
  const spots = useMemo(
    () => (sample ? spotsOf(sample).filter(({ source }) => !bodyOnly || source === 'body') : []),
    [sample, bodyOnly],
  );
  const chosen = picked ?? (bodyOnly ? undefined : likeliest(spots));
  const shown = spots
    .filter(({ path, value }) => !query.trim() || score(query, path, value) > 0)
    .slice(0, SHOWN);
  const failure = problem ?? sample?.error ?? null;
  const sources = { body: 'Body', cookie: 'Cookie', header: 'Header' };
  return (
    <Dialog
      title={title}
      description={
        sample || failure !== null
          ? t('The app just sent the login request once. Click the value to use.')
          : t('Sending the login request once to get a sample response.')
      }
      size="md"
      submitLabel={t('Use this value')}
      submitDisabled={!chosen}
      onClose={() => close()}
      onSubmit={() => chosen && close(chosen)}
    >
      {failure !== null ? (
        <Banner kind="error">
          <span className="selectable">{sentence(failure)}</span>
        </Banner>
      ) : !sample ? (
        <div className={styles.list}>
          <Waiting />
        </div>
      ) : (
        <>
          {sample.status !== null && sample.status >= 400 && (
            <Banner kind="warn" actions={<StatusBadge status={sample.status} />}>
              {t('The server refused the login, so this response may not have a token.')}
            </Banner>
          )}
          {sample.body === null && (
            <Banner>
              {t(
                "The body isn't JSON or is too large, so you can only pick from headers and cookies.",
              )}
            </Banner>
          )}
          <SearchField label={t('Search by name')} value={query} onChange={setQuery} />
          <div role="radiogroup" aria-label={t('Values in the response')} className={styles.list}>
            {shown.map((spot) => (
              <label key={`${spot.source} ${spot.path}`} className={styles.row}>
                <input
                  type="radio"
                  className="sr-only"
                  name={group}
                  checked={same(chosen, spot)}
                  onChange={() => setPicked(spot)}
                />
                <span className={styles.source}>{sources[spot.source]}</span>
                <span className={styles.path} title={spot.path}>
                  {spot.path}
                </span>
                <span className={styles.value}>{spot.value}</span>
              </label>
            ))}
            {!shown.length && <p className={styles.none}>{t('No matching values')}</p>}
            {shown.length === SHOWN && (
              <p className={styles.none}>{t('There are more. Type to search')}</p>
            )}
          </div>
        </>
      )}
      {(failure !== null || sample) && (
        <button type="button" className={styles.again} onClick={() => setRound(round + 1)}>
          {t('Send again')}
        </button>
      )}
    </Dialog>
  );
}
