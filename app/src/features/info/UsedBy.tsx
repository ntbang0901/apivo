import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { ItemName } from '@/ui/ItemName';
import { Group } from './InfoPanel';
import styles from './InfoPanel.module.css';

/** Collections pinning this environment, and other environments taking variables from it. */
export function UsedBy({ id }: { id: string }) {
  const { collections, environments, nodes } = useTree();
  const isPreset = useSession(({ workspace }) => workspace?.environment === id);
  const users = [
    ...collections.flatMap((collection) => {
      const pins = nodes[collection]?.environments ?? [];
      if (!pins.includes(id)) return [];
      return [{ id: collection, note: pins[0] === id ? t('default') : t('pinned') }];
    }),
    ...environments
      .filter((other) => nodes[other]?.extends === id)
      .map((other) => ({ id: other, note: t('takes variables from here') })),
  ];
  return (
    <Group title={t('Used by')}>
      {isPreset && (
        <p className={styles.note}>{t('Preselected the first time this workspace opens.')}</p>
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
        !isPreset && <p className={styles.note}>{t('No collection pins this environment yet.')}</p>
      )}
    </Group>
  );
}
