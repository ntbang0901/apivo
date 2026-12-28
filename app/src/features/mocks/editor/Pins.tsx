import { Trash2 } from 'lucide-react';
import type { MockEndpoints, MockScenario } from '@/engine/api';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import styles from './Scenarios.module.css';

interface Props {
  scenario: MockScenario;
  found: MockEndpoints | null;
  onChange: (pins: MockScenario['pins']) => void;
}

/** Các ví dụ đã ghim trong một kịch bản. */
export function Pins({ scenario, found, onChange }: Props) {
  const pinned = Object.entries(scenario.pins);
  return (
    <section className={styles.pins}>
      <h4 className={styles.label}>{t('Pinned examples')}</h4>
      {pinned.length === 0 && (
        <p className={styles.hint}>
          {t('Nothing pinned yet. Choose an example for each endpoint in Endpoints.')}
        </p>
      )}
      <ul>
        {pinned.map(([request, example]) => {
          const endpoint = found?.endpoints.find((one) => one.request === request);
          const chosen = endpoint?.examples.find((one) => one.id === example);
          return (
            <li key={request} className={styles.pin}>
              <span className="mono">
                {endpoint ? `${endpoint.method} ${endpoint.path}` : t('Request was deleted')}
              </span>
              <span>{chosen ? <ItemName name={chosen.name} /> : t('Example was deleted')}</span>
              <IconButton
                label={t('Unpin')}
                icon={Trash2}
                size="sm"
                onClick={() => {
                  const { [request]: _, ...others } = scenario.pins;
                  onChange(others);
                }}
              />
            </li>
          );
        })}
      </ul>
    </section>
  );
}
