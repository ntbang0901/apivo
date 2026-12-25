import clsx from 'clsx';
import { Separator } from 'react-resizable-panels';
import styles from './Divider.module.css';

/** Nét kẻ kéo được giữa hai khung. */
export function Divider({ hidden = false }: { hidden?: boolean }) {
  return <Separator className={clsx(styles.divider, hidden && styles.hidden)} />;
}
