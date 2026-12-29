import { currentLanguage, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { Skeleton } from '@/ui/Skeleton';
import { useLoaded } from '../../parts/useLoaded';
import { openSample } from '../sample';
import { closeIntro } from '../state';
import styles from './steps.module.css';

/** The try-it field of the welcome screen, prefilled with an address that works offline. */
export function TryIt() {
  const { value, problem } = useLoaded('sample', openSample);
  if (!value && !problem) return <Skeleton shape="lines" />;
  const path = currentLanguage() === 'en' ? 'hello' : 'xin-chao';
  return (
    <>
      <p className={styles.lead}>
        {value
          ? t('The app opened this address on your machine, so it works without a network.')
          : t('Paste an address or a curl command, then send it.')}
      </p>
      <div className={styles.try}>
        {contributions('welcome').map(({ id, component: Try }) => (
          <Try key={id} initial={value ? `${value}/${path}` : ''} onSent={closeIntro} />
        ))}
      </div>
      {problem && <p className={styles.note}>{problem}</p>}
    </>
  );
}
