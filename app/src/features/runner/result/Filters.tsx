import { formatNumber, t } from '@/i18n';
import { SearchField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import type { Loaded } from '../runs';
import styles from './Filters.module.css';
import { changeLook, useLook } from './look';
import type { Filter } from './rows';

/** Chọn xem loại kết quả nào. Loại không có dòng nào thì không hiện, để hàng nút khỏi dài. */
export function Filters({ loaded: { entry } }: { loaded: Loaded }) {
  const { id: run, counts } = entry;
  const { filter, query, comparison } = useLook(run);
  const choices: [Filter, string, number][] = [
    ['all', t('Tất cả'), counts.done],
    ['failed', t('Hỏng'), counts.failed],
    ['error', t('Lỗi gửi'), counts.errors],
    ['passed', t('Đạt'), counts.passed],
    ['skipped', t('Bỏ qua'), counts.skipped],
    ['warned', t('Có cảnh báo'), counts.warned],
    ['broken', t('Mới hỏng'), comparison?.broken.length ?? 0],
    ['fixed', t('Mới hết hỏng'), comparison?.fixed.length ?? 0],
  ];
  return (
    <div className={styles.bar}>
      <Segmented
        label={t('Lọc kết quả')}
        value={filter}
        options={choices
          .filter(([value, , count]) => count > 0 || value === 'all' || value === filter)
          .map(([value, name, count]) => ({ value, label: `${name} ${formatNumber(count)}` }))}
        onChange={(filter) => changeLook(run, { filter })}
      />
      <SearchField
        label={t('Tìm theo tên request')}
        value={query}
        onChange={(query) => changeLook(run, { query })}
        className={styles.search}
      />
    </div>
  );
}
