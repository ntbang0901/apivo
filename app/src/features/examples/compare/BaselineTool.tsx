import { Flag, FlagTriangleRight } from 'lucide-react';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { useDoc, useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Spinner } from '@/ui/Spinner';
import { useRefreshed } from '../../parts/useLoaded';
import { useShown } from '../show';
import styles from './BaselineTool.module.css';
import { openCompare, TYPING, tokenOf } from './sides';

/** Sau mỗi lần gửi: response còn giống mốc hay đã khác mấy chỗ. */
export function BaselineTool({ id }: { id: string }) {
  const baseline = useDoc<'request'>(id)?.examples.find((one) => one.baseline);
  const report = useSends(({ reports }) => reports[id]);
  const response = useShown(id) === null ? report?.response : null;
  const isEditing = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const key = baseline && report && response ? `${report.id} ${tokenOf(baseline)}` : null;
  const compare = async () => {
    if (!baseline || !report || !response) return null;
    return call('example.compare', {
      left: { type: 'example', example: baseline },
      right: { type: 'report', id: report.id, response },
      rules: baseline.rules,
    });
  };
  const { value, problem, isSlow } = useRefreshed(key, compare, isEditing ? TYPING : 0);
  if (!baseline || (!value && !problem && !isSlow)) return null;
  if (isSlow) {
    return (
      <span role="status" className={styles.busy}>
        <Spinner size={13} />
        <span className={styles.words}>{t('Đang so với mốc')}</span>
      </span>
    );
  }
  const isPartial = value === null || value.form === 'missing' || value.form === 'cut';
  const isSame = value?.count === 0;
  const count = value?.count ?? 0;
  const state = !isSame && value ? 'different' : isPartial ? 'unknown' : 'same';
  const words = {
    same: t('Giống mốc'),
    different: t('Khác mốc {count} chỗ', { count }),
    unknown: t('Chưa so hết với mốc'),
  }[state];
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={state === 'different' ? FlagTriangleRight : Flag}
      className={styles[state]}
      title={
        problem ??
        t('Mốc là ví dụ “{name}”. Bấm để xem từng chỗ.', { name: namedOr(baseline.name) })
      }
      aria-label={words}
      onClick={() =>
        openCompare(id, {
          left: { type: 'example', id: baseline.id },
          right: { type: 'shown' },
        })
      }
    >
      <span className={styles.words}>{words}</span>
      {state === 'different' && <span className={styles.number}>{formatNumber(count)}</span>}
    </Button>
  );
}
