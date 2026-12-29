import { Eye, EyeOff, Plus, SquareArrowOutUpRight, Vault } from 'lucide-react';
import { t } from '@/i18n';
import {
  askForVaultItem,
  useVaultItems,
  vaultItemOf,
  vaultPlace,
  vaultTrouble,
} from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import styles from './VaultPick.module.css';
import { useSeen } from './vaultValue';

/** The item name when the whole value is one `{{vault:name}}`. */
export function vaultItemIn(value: unknown): string | null {
  const found = typeof value === 'string' ? /^\{\{([^{}]*)\}\}$/.exec(value) : null;
  return vaultItemOf(found?.[1] ?? '');
}

interface Props {
  value: string;
  /** Takes `{{vault:name}}` to put here. */
  onPick: (place: string) => void;
  /** The suggested name when adding a new item from here. */
  suggestedName?: string;
  size?: 'sm' | 'md';
}

/** The button that picks a vault item for the field beside it, or stores the value just typed. */
export function VaultPick({ value, onPick, suggestedName, size = 'md' }: Props) {
  const items = useVaultItems();
  const current = vaultItemIn(value);
  const isPlain = value.trim() !== '' && !value.includes('{{');
  const add = async () => {
    const name = await askForVaultItem({
      ...(suggestedName ? { name: suggestedName } : {}),
      ...(isPlain ? { value } : {}),
    });
    if (name) onPick(vaultPlace(name));
  };
  const entries = (): MenuEntry[] => [
    { heading: items.length ? t('Use a vault value') : t('The vault is empty') },
    ...items.map(({ name, note }) => ({
      label: name,
      hint: vaultTrouble(name, items) ?? note,
      checked: name === current,
      onSelect: () => onPick(vaultPlace(name)),
    })),
    '-',
    {
      label: isPlain ? t('Move the typed value to the vault…') : t('Add to the vault…'),
      icon: Plus,
      onSelect: () => void add(),
    },
    current !== null && {
      label: t('Open in the vault'),
      icon: SquareArrowOutUpRight,
      onSelect: () => openVault(current),
    },
  ];
  return (
    <Menu items={entries} align="end">
      <IconButton
        label={t('Choose from the vault')}
        icon={Vault}
        size={size}
        active={current !== null}
      />
    </Menu>
  );
}

/** The real value of the item the field above reads, to check it is the right one. */
export function VaultValue({ value }: { value: string }) {
  const items = useVaultItems();
  const name = vaultItemIn(value);
  const item = items.find((one) => one.name === name);
  const { value: seen, toggle } = useSeen(item);
  if (name === null) return null;
  const trouble = vaultTrouble(name, items);
  if (trouble) return <p className={styles.trouble}>{trouble}</p>;
  return (
    <p className={styles.value}>
      {t('Value in the vault:')}{' '}
      <span className={seen === null ? undefined : 'mono selectable'}>{seen ?? '••••••••'}</span>
      <IconButton
        label={seen === null ? t('Show value') : t('Hide value')}
        icon={seen === null ? Eye : EyeOff}
        size="sm"
        onClick={() => void toggle()}
      />
    </p>
  );
}
