import type { SendReport } from '@/engine/api';
import { explainStatus } from '@/features/parts/statuses';
import { Button } from '@/ui/Button';
import { adviceFor } from '../advice';
import { CopyValue } from './CopyValue';
import styles from './cards.module.css';

interface Props {
  id: string;
  report: SendReport;
  /** Called before doing what the user picked, so the card does not cover the result. */
  onLeave: () => void;
}

export function StatusCard({ id, report, onLeave }: Props) {
  const { response } = report;
  if (!response) return null;
  const advice = adviceFor(id, report);
  const status = `${response.status} ${response.reason}`.trim();
  return (
    <div className={styles.card}>
      <CopyValue className={styles.title}>{status}</CopyValue>
      <p className="selectable">{explainStatus(response.status)}</p>
      {advice && <p className={styles.advice}>{advice.text}</p>}
      {advice && advice.steps.length > 0 && (
        <div className={styles.steps}>
          {advice.steps.map(({ label, run }) => (
            <Button
              key={label}
              size="sm"
              onClick={() => {
                onLeave();
                run();
              }}
            >
              {label}
            </Button>
          ))}
        </div>
      )}
    </div>
  );
}
