import { call } from '@/engine/client';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import { useRemote } from './remote';
import styles from './server.module.css';

/** Narrows a role or a key to one collection. Faded until there is one to pick, so a form stays put. */
export function CollectionSelect({
  server,
  workspace,
  value,
  onChange,
}: {
  server: string;
  workspace: string;
  value: string;
  onChange: (next: string) => void;
}) {
  const found = useRemote(`${server}/collections/${workspace}`, () =>
    call('remote.collections', { server, workspace }),
  );
  if (found.problem) return <span className={styles.dim}>{found.problem.message}</span>;
  const collections = found.data ?? [];
  return (
    <Select
      label={t('Collection')}
      disabled={!collections.length}
      value={value}
      options={[
        { value: '', label: t('Every collection') },
        ...collections.map((one) => ({ value: one.id, label: namedOr(one.name) })),
      ]}
      onChange={onChange}
    />
  );
}
