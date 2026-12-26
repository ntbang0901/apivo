import { ArrowDownToLine, Clock, Copy, Eye, Trash2 } from 'lucide-react';
import type { ConsoleEntry } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { formatDate, t } from '@/i18n';
import { platform } from '@/platform';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import styles from './ConsoleView.module.css';
import { TIME } from './EntryRow';
import { type Filter, textOf } from './entries';
import { showSecrets, useUnmasked } from './masking';
import { clearConsole } from './state';

interface Props {
  filter: Filter;
  onFilter: (filter: Filter) => void;
  query: string;
  onQuery: (query: string) => void;
  timed: boolean;
  onTimed: (timed: boolean) => void;
  /** Những dòng đang hiện, chưa gộp. */
  shown: ConsoleEntry[];
  isEmpty: boolean;
}

export function ConsoleBar(props: Props) {
  const { filter, onFilter, query, onQuery, timed, onTimed, shown, isEmpty } = props;
  const unmasked = useUnmasked();
  return (
    <div className={styles.bar}>
      <Segmented
        label={t('Lọc theo loại')}
        value={filter}
        options={[
          { value: 'all', label: t('Tất cả') },
          { value: 'error', label: t('Lỗi') },
          { value: 'warn', label: t('Cảnh báo') },
          { value: 'log', label: t('Script in ra') },
          { value: 'network', label: t('Mạng') },
        ]}
        onChange={onFilter}
      />
      <SearchField
        label={t('Tìm trong console')}
        value={query}
        onChange={onQuery}
        className={styles.search}
      />
      {/* Đi cùng nhau khi hàng hẹp phải xuống dòng. */}
      <div className={styles.tools}>
        <IconButton
          label={t('Hiện giờ ở đầu dòng')}
          icon={Clock}
          size="sm"
          active={timed}
          onClick={() => onTimed(!timed)}
        />
        <IconButton
          label={t('Hiện giá trị bí mật')}
          icon={Eye}
          size="sm"
          active={unmasked}
          onClick={() => void showSecrets(!unmasked)}
        />
        <IconButton
          label={t('Chép các dòng đang hiện')}
          icon={Copy}
          size="sm"
          disabled={!shown.length}
          onClick={() => void copyText(report(shown))}
        />
        <IconButton
          label={t('Lưu các dòng đang hiện thành file…')}
          icon={ArrowDownToLine}
          size="sm"
          disabled={!shown.length}
          onClick={() => void save(shown)}
        />
        <IconButton
          label={t('Xóa console')}
          icon={Trash2}
          size="sm"
          disabled={isEmpty}
          onClick={() => void clearConsole()}
        />
      </div>
    </div>
  );
}

const report = (entries: ConsoleEntry[]) =>
  entries
    .map((entry) =>
      [formatDate(entry.at, TIME), entry.name, textOf(entry)].filter(Boolean).join('  '),
    )
    .join('\n');

async function save(entries: ConsoleEntry[]): Promise<void> {
  await attempt(t('Chưa lưu được console'), async () => {
    const path = await platform.pickSavePath({ title: t('Lưu console'), name: 'console.txt' });
    if (!path) return;
    await call('console.save', { path, text: `${report(entries)}\n` });
    toast(t('Đã lưu console'), { kind: 'ok', description: path });
  });
}
