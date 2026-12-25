import { contributions } from './registry';
import styles from './StatusBar.module.css';

export function StatusBar() {
  const items = contributions('status');
  const side = (wanted: 'left' | 'right') =>
    items.filter(({ side }) => side === wanted).map(({ id, component: Item }) => <Item key={id} />);
  return (
    <footer className={styles.bar}>
      <div className={styles.side}>{side('left')}</div>
      <div className={styles.side}>{side('right')}</div>
    </footer>
  );
}
