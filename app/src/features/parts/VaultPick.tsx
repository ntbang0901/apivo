import { Eye, EyeOff, Plus, SquareArrowOutUpRight, Vault } from 'lucide-react';
import type { VaultItemView } from '@/engine/api';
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

/** Tên mục khi cả giá trị chỉ là một chỗ `{{vault:tên}}`. */
export function vaultItemIn(value: unknown): string | null {
  const found = typeof value === 'string' ? /^\{\{([^{}]*)\}\}$/.exec(value) : null;
  return vaultItemOf(found?.[1] ?? '');
}

interface Props {
  value: string;
  /** Nhận `{{vault:tên}}` để đặt vào chỗ này. */
  onPick: (place: string) => void;
  /** Tên gợi ý khi thêm mục mới từ đây. */
  suggestedName?: string;
  size?: 'sm' | 'md';
}

/** Nút chọn một mục trong két cho ô bên cạnh, hoặc cất luôn giá trị vừa gõ. */
export function VaultPick({ value, onPick, suggestedName, size = 'md' }: Props) {
  const items = useVaultItems();
  const current = vaultItemIn(value);
  const isPlain = value.trim() !== '' && !value.includes('{{');
  const add = async () => {
    const name = await askForVaultItem({
      ...(suggestedName ? { name: freeName(suggestedName, items) } : {}),
      ...(isPlain ? { value } : {}),
    });
    if (name) onPick(vaultPlace(name));
  };
  const entries = (): MenuEntry[] => [
    { heading: items.length ? t('Lấy từ két') : t('Két đang trống') },
    ...items.map(({ name, note }) => ({
      label: name,
      hint: vaultTrouble(name, items) ?? note,
      checked: name === current,
      onSelect: () => onPick(vaultPlace(name)),
    })),
    '-',
    {
      label: isPlain ? t('Cất giá trị đang gõ vào két…') : t('Thêm vào két…'),
      icon: Plus,
      onSelect: () => void add(),
    },
    current !== null && {
      label: t('Mở trong két'),
      icon: SquareArrowOutUpRight,
      onSelect: () => openVault(current),
    },
  ];
  return (
    <Menu items={entries} align="end">
      <IconButton label={t('Chọn từ két')} icon={Vault} size={size} active={current !== null} />
    </Menu>
  );
}

function freeName(name: string, items: VaultItemView[]): string {
  const taken = new Set(items.map((item) => item.name));
  if (!taken.has(name)) return name;
  for (let count = 2; ; count++) if (!taken.has(`${name} ${count}`)) return `${name} ${count}`;
}

/** Giá trị thật của mục mà ô bên trên đang lấy, để kiểm tra đúng cái cần không. */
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
      {t('Giá trị trong két:')}{' '}
      <span className={seen === null ? undefined : 'mono selectable'}>{seen ?? '••••••••'}</span>
      <IconButton
        label={seen === null ? t('Hiện giá trị') : t('Che giá trị')}
        icon={seen === null ? Eye : EyeOff}
        size="sm"
        onClick={() => void toggle()}
      />
    </p>
  );
}
