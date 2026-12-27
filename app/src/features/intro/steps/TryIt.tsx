import { call } from '@/engine/client';
import { currentLanguage, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { Skeleton } from '@/ui/Skeleton';
import { useLoaded } from '../../parts/useLoaded';
import { closeIntro } from '../state';
import styles from './steps.module.css';

/** Ô gửi thử của màn chào, điền sẵn một địa chỉ chạy được không cần mạng. */
export function TryIt() {
  const { value, problem } = useLoaded('sample', () => call('intro.sample'));
  if (!value && !problem) return <Skeleton shape="lines" />;
  const path = currentLanguage() === 'en' ? 'hello' : 'xin-chao';
  return (
    <>
      <p className={styles.lead}>
        {value
          ? t('Địa chỉ dưới đây do chính app mở trên máy bạn, nên không cần mạng.')
          : t('Dán một địa chỉ hay lệnh curl rồi gửi.')}
      </p>
      <div className={styles.try}>
        {contributions('welcome').map(({ id, component: Try }) => (
          <Try key={id} initial={value ? `${value.url}/${path}` : ''} onSent={closeIntro} />
        ))}
      </div>
      {problem && <p className={styles.note}>{problem}</p>}
    </>
  );
}
