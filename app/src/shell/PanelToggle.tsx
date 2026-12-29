import { Tooltip } from '@/ui/Tooltip';
import { PanelIcon } from './PanelIcon';
import styles from './StatusBar.module.css';
import { useShortcut } from './shortcuts';

interface Props {
  side: 'left' | 'right';
  label: string;
  command: string;
  open: boolean;
  disabled?: boolean;
  onClick: () => void;
}

/** The sidebar and right panel toggle buttons at both ends of the status bar. */
export function PanelToggle({ side, label, command, open, disabled, onClick }: Props) {
  return (
    <Tooltip content={label} shortcut={useShortcut(command)} side="top">
      <button
        type="button"
        aria-label={label}
        aria-pressed={open}
        disabled={disabled}
        className={styles.toggle}
        onClick={onClick}
      >
        <PanelIcon side={side} open={open} />
      </button>
    </Tooltip>
  );
}
