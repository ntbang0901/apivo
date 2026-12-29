import clsx from 'clsx';
import { Braces, Copy, Eye, EyeOff, Link2, PencilLine, Trash2, Unplug } from 'lucide-react';
import type { VaultItemView, VaultUse } from '@/engine/api';
import { formatDate, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { PathText } from '@/shell/PathText';
import { nodeOf } from '@/state/tree';
import { vaultPlace } from '@/state/vault';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu } from '@/ui/Menu';
import { Checkbox } from '@/ui/Toggle';
import { useSeen } from '../parts/vaultValue';
import { copyValue, removeItems, setEnabled } from './actions';
import { editItem } from './ItemDialog';
import styles from './ItemTable.module.css';
import { openUse, placeName } from './uses';

interface Props {
  item: VaultItemView;
  uses: VaultUse[];
  picked: boolean;
  onPick: (picked: boolean) => void;
}

export function ItemRow({ item, uses, picked, onPick }: Props) {
  const { name, note, domains, enabled, usedAt } = item;
  const edit = () => void editItem(item, uses.length);
  return (
    <tr data-row={name} className={clsx(!enabled && styles.off)} aria-selected={picked}>
      <td className={styles.tick}>
        <Checkbox
          hideLabel
          label={t('Select {name}', { name })}
          checked={picked}
          onChange={onPick}
        />
      </td>
      <td>
        <button type="button" className={styles.name} title={name} onClick={edit}>
          {name}
        </button>
        {note && (
          <div className={styles.note} title={note}>
            {note}
          </div>
        )}
      </td>
      <td>
        <Value item={item} onFill={edit} />
      </td>
      <td className={styles.domains}>
        {domains.length ? (
          <span className={clsx(styles.cut, 'mono')} title={domains.join('\n')}>
            {domains.join(', ')}
          </span>
        ) : (
          <span className={styles.none}>{t('Any host')}</span>
        )}
      </td>
      <td>
        <Uses name={name} uses={uses} />
      </td>
      <td className={clsx(styles.when, styles.usedAt)}>
        {usedAt === null ? (
          <span className={styles.none}>{t('Never used')}</span>
        ) : (
          <time title={formatDate(usedAt, { dateStyle: 'medium', timeStyle: 'short' })}>
            {formatAgo(usedAt)}
          </time>
        )}
      </td>
      <td className={styles.tick}>
        <Checkbox
          hideLabel
          label={enabled ? t('Turn off {name}', { name }) : t('Turn on {name}', { name })}
          checked={enabled}
          onChange={(on) => void setEnabled(item, on)}
        />
      </td>
      <td>
        <span className={styles.actions}>
          <IconButton
            label={t('Copy {place}', { place: vaultPlace(name) })}
            icon={Braces}
            size="sm"
            onClick={() => void copyText(vaultPlace(name))}
          />
          <IconButton
            label={t('Delete {name}', { name })}
            icon={Trash2}
            size="sm"
            onClick={() => void removeItems([item])}
          />
        </span>
      </td>
    </tr>
  );
}

/** The `kv2:` prefix only tells the app how to read it; drop it to leave room for what the user needs. */
const shortPlace = (place: string) => place.replace(/^kv[12]:([^:]*):/, '$1/');

function Value({ item, onFill }: { item: VaultItemView; onFill: () => void }) {
  const { value, toggle } = useSeen(item);
  const { name, place, storeName } = item;
  if (place !== null && storeName === null) {
    return (
      <Button size="sm" variant="ghost" icon={Unplug} className={styles.fill} onClick={onFill}>
        {t('The store was deleted')}
      </Button>
    );
  }
  if (!item.hasValue) {
    return (
      <Button size="sm" variant="ghost" icon={PencilLine} className={styles.fill} onClick={onFill}>
        {t('Add a value')}
      </Button>
    );
  }
  return (
    <span className={styles.value}>
      {place !== null && value === null ? (
        <span className={styles.from} title={`${storeName} · ${place}`}>
          <Link2 size={13} aria-label={t('Fetched from an external store')} role="img" />
          <span className={styles.lines}>
            {/* In a narrow column keep the end: the secret name and its key. */}
            <PathText path={shortPlace(place)} className="mono" />
            <span className={clsx(styles.cut, styles.note)}>{storeName}</span>
          </span>
        </span>
      ) : (
        <span className={clsx(styles.cut, 'mono', value !== null && 'selectable')}>
          {value ?? '••••••••'}
        </span>
      )}
      <IconButton
        label={value === null ? t('Show the value of {name}', { name }) : t('Hide value')}
        icon={value === null ? Eye : EyeOff}
        size="sm"
        onClick={() => void toggle()}
      />
      <IconButton
        label={t('Copy the value of {name}', { name })}
        icon={Copy}
        size="sm"
        onClick={() => void copyValue(item)}
      />
    </span>
  );
}

function Uses({ name, uses }: { name: string; uses: VaultUse[] }) {
  if (!uses.length) return <span className={styles.none}>{t('Nowhere')}</span>;
  const items = () => [
    { heading: t('In this workspace') },
    ...uses.map((use) => ({
      label: nodeOf(use.item)?.name ?? (use.label || t('Globals')),
      hint: placeName(use.place),
      onSelect: () => void openUse(use),
    })),
  ];
  return (
    <Menu items={items}>
      <button
        type="button"
        className={styles.uses}
        aria-label={t('Show {count} {count:place|places} using {name}', {
          count: uses.length,
          name,
        })}
      >
        {t('{count} {count:place|places}', { count: uses.length })}
      </button>
    </Menu>
  );
}
