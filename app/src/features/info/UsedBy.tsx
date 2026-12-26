import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';
import { Group } from './InfoPanel';
import styles from './InfoPanel.module.css';

/** Collection ghim môi trường này, và những môi trường khác lấy thêm biến từ nó. */
export function UsedBy({ id }: { id: string }) {
  const { collections, environments, nodes } = useTree();
  const isPreset = useSession(({ workspace }) => workspace?.environment === id);
  const users = [
    ...collections.flatMap((collection) => {
      const pins = nodes[collection]?.environments ?? [];
      if (!pins.includes(id)) return [];
      return [{ id: collection, note: pins[0] === id ? t('mặc định') : t('có ghim') }];
    }),
    ...environments
      .filter((other) => nodes[other]?.extends === id)
      .map((other) => ({ id: other, note: t('lấy thêm biến từ đây') })),
  ];
  return (
    <Group title={t('Nơi đang dùng')}>
      {isPreset && (
        <p className={styles.note}>{t('Được chọn sẵn khi mở workspace này lần đầu.')}</p>
      )}
      {users.length > 0 ? (
        <ul className={styles.path}>
          {users.map((user) => {
            const node = nodes[user.id];
            return (
              node && (
                <li key={user.id}>
                  <button type="button" className={styles.level} onClick={() => openItem(user.id)}>
                    <ItemIcon node={node} />
                    <span>
                      <ItemName name={node.name} /> <small>{user.note}</small>
                    </span>
                  </button>
                </li>
              )
            );
          })}
        </ul>
      ) : (
        !isPreset && (
          <p className={styles.note}>{t('Chưa có collection nào ghim môi trường này.')}</p>
        )
      )}
    </Group>
  );
}
