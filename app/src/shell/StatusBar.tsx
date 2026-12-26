import { ContextMenu } from '@/ui/Menu';
import { barMenu, useBar } from './bars';
import { contributions } from './registry';
import { Safe } from './Safe';
import styles from './StatusBar.module.css';

export function StatusBar() {
  const items = useBar('status', contributions('status'));
  const side = (wanted: 'left' | 'right') =>
    items
      .filter(({ side }) => side === wanted)
      .map(({ id, component: Item }) => (
        <div key={id} data-bar-item={id} className={styles.slot}>
          <Safe place={`status:${id}`} small>
            <Item />
          </Safe>
        </div>
      ));
  return (
    <ContextMenu items={(target) => barMenu('status', target)}>
      <footer className={styles.bar} data-region="status">
        <div className={styles.side}>{side('left')}</div>
        <div className={styles.side}>{side('right')}</div>
      </footer>
    </ContextMenu>
  );
}
