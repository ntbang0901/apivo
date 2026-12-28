import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { changeTab, useRunTab, wayOf } from '../tab';
import { Choice } from './Options';
import { RequestList } from './RequestList';
import styles from './Setup.module.css';

export function Setup({ tab }: { tab: string }) {
  const state = useRunTab(tab);
  const ways = contributions('runWays');
  const way = wayOf(state);
  return (
    <div className={styles.setup}>
      <RequestList tab={tab} />
      <section className={styles.options} aria-label={t('Run configuration')}>
        {ways.length > 1 && (
          <Choice
            label={t('Run configuration')}
            value={way?.id ?? ''}
            options={ways.map(({ id, title }) => ({ value: id, label: title() }))}
            onChange={(way) => changeTab(tab, { way })}
          />
        )}
        {way && <way.options key={way.id} id={tab} />}
      </section>
    </div>
  );
}
