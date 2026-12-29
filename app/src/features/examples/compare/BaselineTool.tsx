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

/** After each send: whether the response still matches the baseline or differs in how many places. */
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
        <span data-shed="2">{t('Comparing with baseline')}</span>
      </span>
    );
  }
  const isPartial = value === null || value.form === 'missing' || value.form === 'cut';
  const isSame = value?.count === 0;
  const count = value?.count ?? 0;
  const state = !isSame && value ? 'different' : isPartial ? 'unknown' : 'same';
  const words = {
    same: t('Matches baseline'),
    different: t('{count} {count:difference|differences} from baseline', { count }),
    unknown: t('Partly compared with baseline'),
  }[state];
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={state === 'different' ? FlagTriangleRight : Flag}
      className={styles[state]}
      data-shed="10"
      title={
        problem ??
        t('The baseline is the example “{name}”. Select to see each difference.', {
          name: namedOr(baseline.name),
        })
      }
      aria-label={words}
      onClick={() =>
        openCompare(id, {
          left: { type: 'example', id: baseline.id },
          right: { type: 'shown' },
        })
      }
    >
      <span data-shed="2">{words}</span>
      {state === 'different' && <span className={styles.number}>{formatNumber(count)}</span>}
    </Button>
  );
}
