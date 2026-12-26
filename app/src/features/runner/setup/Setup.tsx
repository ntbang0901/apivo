import { Options } from './Options';
import { RequestList } from './RequestList';
import styles from './Setup.module.css';

export function Setup({ tab }: { tab: string }) {
  return (
    <div className={styles.setup}>
      <RequestList tab={tab} />
      <Options tab={tab} />
    </div>
  );
}
