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
  /** Request đăng nhập sẽ được gửi thật để có response mẫu. */
  request: string;
  /** Chỉ nhận giá trị trong body. */
  bodyOnly?: boolean;
}

/** Gửi request đăng nhập một lần rồi cho người dùng bấm vào giá trị cần lấy. */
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
          ? t('App vừa gửi request đăng nhập một lần. Bấm vào giá trị cần lấy.')
          : t('App đang gửi request đăng nhập một lần để lấy response mẫu.')
      }
      size="md"
      submitLabel={t('Lấy giá trị này')}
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
              {t('Server không cho đăng nhập nên response này có thể không có token.')}
            </Banner>
          )}
          {sample.body === null && (
            <Banner>
              {t('Body không phải JSON hoặc quá lớn, nên chỉ chọn được trong header và cookie.')}
            </Banner>
          )}
          <SearchField label={t('Tìm theo tên')} value={query} onChange={setQuery} />
          <div role="radiogroup" aria-label={t('Giá trị trong response')} className={styles.list}>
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
            {!shown.length && <p className={styles.none}>{t('Không có giá trị nào khớp')}</p>}
            {shown.length === SHOWN && (
              <p className={styles.none}>{t('Còn nữa, gõ vài chữ để tìm')}</p>
            )}
          </div>
        </>
      )}
      {(failure !== null || sample) && (
        <button type="button" className={styles.again} onClick={() => setRound(round + 1)}>
          {t('Gửi lại')}
        </button>
      )}
    </Dialog>
  );
}
