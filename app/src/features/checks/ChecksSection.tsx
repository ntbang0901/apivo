import type { CheckDoc, ParentLevel } from '@/engine/api';
import { showChecks } from '@/features/parts/checks';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useLevels } from '@/state/inherited';
import { useSends } from '@/state/send';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import styles from './Checks.module.css';
import { CheckTable } from './CheckTable';

const change = (id: string) => (rows: (now: CheckDoc[]) => CheckDoc[]) =>
  editDoc<'request'>(id, ({ checks }) => ({ checks: rows(checks) }));

/** The Checks section of a request. */
export function RequestChecks({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(id);
  const report = useSends((state) => state.reports[id] ?? null);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <CheckTable
        id={id}
        rows={doc.checks}
        onChange={change(id)}
        examples={doc.examples}
        variables={variables}
        report={report}
      />
      <Inherited id={id} />
    </div>
  );
}

/** The Checks section of a folder or collection. */
export function GroupChecks({ id }: { id: string }) {
  const doc = useDoc<'folder'>(id);
  const variables = useVariables(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <p className={styles.hint}>{t('These rows apply to every request inside.')}</p>
      <CheckTable
        id={id}
        rows={doc.checks}
        onChange={change(id)}
        examples={null}
        variables={variables}
        report={null}
      />
      <Inherited id={id} />
    </div>
  );
}

/** Rows of parent levels run here too, but are edited at their own level. */
function Inherited({ id }: { id: string }) {
  const levels = useLevels(id).filter(({ checks }) => checks.some(({ enabled }) => enabled));
  return levels.map((level) => <Level key={level.id} level={level} />);
}

function Level({ level }: { level: ParentLevel }) {
  const count = level.checks.filter(({ enabled }) => enabled).length;
  return (
    <p className={styles.inherited}>
      {t('{count} more {count:check|checks} from “{name}”', {
        count,
        name: namedOr(level.name),
      })}
      <Button size="sm" variant="ghost" onClick={() => showChecks(level.id)}>
        {t('Open that table')}
      </Button>
    </p>
  );
}
