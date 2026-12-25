import type { SendReport } from '@/engine/api';
import { explainStatus } from '@/features/parts/statuses';
import { Button } from '@/ui/Button';
import { adviceFor } from '../advice';
import styles from './cards.module.css';

export function StatusCard({ id, report }: { id: string; report: SendReport }) {
  const { response } = report;
  if (!response) return null;
  const advice = adviceFor(id, report);
  return (
    <>
      <strong className="selectable">
        {response.status} {response.reason}
      </strong>
      <p className="selectable">{explainStatus(response.status)}</p>
      {advice && <p className={styles.advice}>{advice.text}</p>}
      {advice && advice.steps.length > 0 && (
        <div className={styles.steps}>
          {advice.steps.map(({ label, run }) => (
            <Button key={label} size="sm" onClick={run}>
              {label}
            </Button>
          ))}
        </div>
      )}
    </>
  );
}
