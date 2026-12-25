import { ChevronDown, Layers } from 'lucide-react';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTree } from '@/state/tree';
import { useActiveEnvironment } from '@/state/variables';
import { Menu } from '@/ui/Menu';
import { useEnvironmentsView } from './actions';
import styles from './EnvironmentPicker.module.css';
import { pickerItems } from './menu';

/** Nút chọn môi trường ở thanh tiêu đề. Mọi request đều dùng môi trường này. */
export function EnvironmentPicker() {
  const active = useActiveEnvironment();
  const node = useTree(({ nodes }) => (active ? nodes[active] : undefined));
  const open = useEnvironmentsView(({ picking }) => picking);
  const name = node?.name ?? t('Không có môi trường');
  return (
    <Menu
      align="end"
      open={open}
      onOpenChange={(picking) => useEnvironmentsView.setState({ picking })}
      items={pickerItems}
    >
      <button
        type="button"
        className={styles.picker}
        data-none={!node || undefined}
        aria-label={t('Môi trường: {name}', { name })}
      >
        {node ? <ItemIcon node={node} /> : <Layers size={14} aria-hidden />}
        <span className={styles.name}>{name}</span>
        <ChevronDown size={13} aria-hidden className={styles.arrow} />
      </button>
    </Menu>
  );
}
