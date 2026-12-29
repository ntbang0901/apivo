import { Layers, Pin, Star, X } from 'lucide-react';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { makeDefault, pin, unpin, usePins } from '@/state/pins';
import { openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { attempt } from './items';
import styles from './PinnedEnvironments.module.css';

/** Environments to use with a collection. The first turns on by itself when the user moves there. */
export function PinnedEnvironments({ collection }: { collection: string }) {
  const { environments, nodes } = useTree();
  const pins = usePins(collection);
  const others = environments.filter((id) => !pins.includes(id));
  const change = (work: typeof pin, id: string) =>
    void attempt(t("Couldn't change the pinned environments"), () => work(collection, id));
  return (
    <div>
      <h3 className={styles.label}>{t('Recommended environments')}</h3>
      {pins.length > 0 ? (
        <ul className={styles.list} aria-label={t('Recommended environments')}>
          {pins.map((id, index) => {
            const node = nodes[id];
            if (!node) return null;
            const { name } = node;
            return (
              <li key={id} className={styles.row}>
                <button type="button" className={styles.open} onClick={() => openItem(id)}>
                  <ItemIcon node={node} />
                  <span className={styles.name}>{name}</span>
                </button>
                {index === 0 ? (
                  <span className={styles.note}>{t('default')}</span>
                ) : (
                  <IconButton
                    label={t('Make {name} the default', { name })}
                    icon={Star}
                    size="sm"
                    onClick={() => change(makeDefault, id)}
                  />
                )}
                <IconButton
                  label={t('Unpin {name}', { name })}
                  icon={X}
                  size="sm"
                  onClick={() => change(unpin, id)}
                />
              </li>
            );
          })}
        </ul>
      ) : (
        <p className={styles.hint}>
          {environments.length > 0
            ? t('Pin an environment and the app switches to it when you move to this collection.')
            : t('This workspace has no environments yet.')}
        </p>
      )}
      {others.length > 0 && (
        <Menu
          items={others.map((id) => ({
            label: nodes[id]?.name ?? id,
            icon: Layers,
            color: nodes[id]?.color ?? undefined,
            onSelect: () => change(pin, id),
          }))}
        >
          <Button size="sm" icon={Pin}>
            {t('Pin an environment')}
          </Button>
        </Menu>
      )}
    </div>
  );
}
