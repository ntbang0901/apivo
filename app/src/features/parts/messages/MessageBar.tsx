import { Ellipsis, Save, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { MessageFilter, MessageSide } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { undoable } from '../undo';
import { sideName } from './MessageRow';
import styles from './Messages.module.css';

const TYPING = 150;

/** Những gì người dùng đang chọn để xem. */
export interface Chosen {
  text: string;
  side: MessageSide | null;
  label: string | null;
}

interface Props {
  log: string;
  labels?: string[] | undefined;
  filter: MessageFilter;
  chosen: Chosen;
  onChoose: (chosen: Chosen) => void;
  /** Số tin đang xem được. */
  found: number;
  more: MenuEntry[];
}

export function MessageBar({ log, labels, filter, chosen, onChoose, found, more }: Props) {
  const [typed, setTyped] = useState(chosen.text);
  useEffect(() => {
    if (typed.trim() === chosen.text) return;
    const timer = setTimeout(() => onChoose({ ...chosen, text: typed.trim() }), TYPING);
    return () => clearTimeout(timer);
  }, [typed, chosen, onChoose]);
  const isFiltered = Object.keys(filter).length > 0;

  const clear = async () => {
    try {
      await call('live.clear', { log });
      undoable(t('Đã xóa các tin'), async () => {
        if (await call('live.restore', { log })) return;
        toast(t('Không còn đưa lại được các tin đã xóa'), { kind: 'warn' });
      });
    } catch (error) {
      toastError(t('Chưa xóa được các tin'), error);
    }
  };

  const save = async () => {
    try {
      const name = 'tin-nhan.jsonl';
      const path = await platform.pickSavePath({ title: t('Lưu các tin'), name });
      if (!path) return;
      await call('live.save', { log, filter, path });
      toast(t('Đã lưu các tin'), { kind: 'ok', description: path });
    } catch (error) {
      toastError(t('Chưa lưu được các tin'), error);
    }
  };

  return (
    <div className={styles.bar}>
      <SearchField
        label={t('Tìm trong tin')}
        value={typed}
        onChange={setTyped}
        className={styles.search}
      />
      <Select<MessageSide | null>
        size="sm"
        label={t('Chiều của tin')}
        value={chosen.side}
        options={[
          { value: null, label: t('Mọi chiều') },
          ...(['received', 'sent', 'other'] as const).map((value) => ({
            value,
            label: sideName(value),
          })),
        ]}
        onChange={(side) => onChoose({ ...chosen, side })}
      />
      {!!labels?.length && (
        <Select<string | null>
          size="sm"
          label={t('Nhãn của tin')}
          value={chosen.label}
          options={[
            { value: null, label: t('Mọi nhãn') },
            ...labels.map((value) => ({ value, label: value })),
          ]}
          onChange={(label) => onChoose({ ...chosen, label })}
        />
      )}
      <span role="status" className={styles.count}>
        {isFiltered
          ? t('{count} tin khớp', { count: formatNumber(found) })
          : t('{count} tin', { count: formatNumber(found) })}
      </span>
      <div className={styles.actions}>
        <IconButton
          label={t('Xóa các tin')}
          icon={Trash2}
          size="sm"
          disabled={!found && !isFiltered}
          onClick={() => void clear()}
        />
        <Menu
          align="end"
          items={[
            {
              label: isFiltered ? t('Lưu các tin đang lọc ra file…') : t('Lưu các tin ra file…'),
              icon: Save,
              disabled: !found,
              onSelect: () => void save(),
            },
            ...more,
          ]}
        >
          <IconButton label={t('Việc khác với danh sách tin')} icon={Ellipsis} size="sm" />
        </Menu>
      </div>
    </div>
  );
}
