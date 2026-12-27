import { t } from '@/i18n';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { contributions, findCommand, isUsable, runCommand, type ToolEntry } from './registry';
import styles from './StatusBar.module.css';
import { shortcutOf } from './shortcuts';

/** Hẹp hơn chừng này thì thanh dưới giấu Biến toàn cục và Két (xem CSS), nên chúng vào đây. */
const NARROW = 640;
const MOVED = ['environment.globals', 'vault.open'];

function entry({ title, icon, command, note, run }: ToolEntry): MenuEntry {
  const known = command ? findCommand(command) : undefined;
  return {
    label: title(),
    icon,
    hint: note?.(),
    shortcut: known && shortcutOf(known),
    disabled: known !== undefined && !isUsable(known),
    onSelect: () => void run(),
  };
}

function moved(id: string): MenuEntry {
  const command = findCommand(id);
  return command && { label: command.title(), icon: command.icon, onSelect: () => runCommand(id) };
}

export function ToolsStatus() {
  const items = (): MenuEntry[] => {
    const bar = document.querySelector<HTMLElement>('[data-region="status"]');
    const isNarrow = bar !== null && bar.offsetWidth < NARROW;
    return [
      ...contributions('tools').map(entry),
      ...(isNarrow ? ['-' as const, ...MOVED.map(moved)] : []),
    ];
  };
  return (
    <Menu side="top" align="end" items={items}>
      <button type="button" className={styles.item}>
        {t('Công cụ')}
      </button>
    </Menu>
  );
}
