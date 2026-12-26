import { ChevronDown } from 'lucide-react';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { ask } from '@/ui/dialogs';
import { MethodLabel } from '@/ui/Labels';
import { Menu, type MenuEntry } from '@/ui/Menu';
import styles from './MethodMenu.module.css';

const COMMON = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'];
const NONE: string[] = [];

interface Props {
  method: string;
  onChange: (method: string) => void;
  /** Đứng cuối menu, đọc lại mỗi lần mở. */
  more?: () => MenuEntry[];
}

/** Các method quen thuộc, và cả method người dùng tự đặt. */
export function MethodMenu({ method, onChange, more }: Props) {
  const [own, setOwn] = useMemory<string[]>('methods', NONE, 'app');
  const other = async () => {
    const answer = await ask({
      title: t('Dùng method khác'),
      label: t('Tên method'),
      placeholder: 'PURGE',
      check: (value) =>
        /^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/.test(value.trim())
          ? null
          : t('Tên có ký tự không dùng được'),
    });
    if (!answer) return;
    const name = answer.toUpperCase();
    if (!COMMON.includes(name) && !own.includes(name)) setOwn([...own, name]);
    onChange(name);
  };
  const known = [...COMMON, ...own, ...([...COMMON, ...own].includes(method) ? [] : [method])];
  return (
    <Menu
      items={() => [
        ...known.map((name) => ({
          label: name,
          checked: name === method,
          onSelect: () => onChange(name),
        })),
        '-',
        { label: t('Method khác…'), onSelect: () => void other() },
        ...(more?.() ?? []),
      ]}
    >
      <button
        type="button"
        className={styles.trigger}
        aria-label={t('Method: {method}', { method })}
      >
        <MethodLabel method={method} />
        <ChevronDown size={13} aria-hidden />
      </button>
    </Menu>
  );
}
