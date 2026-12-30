import { call } from '@/engine/client';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import { useRemote } from './remote';
import styles from './server.module.css';

/** Narrows a role or a key to one collection. Shows nothing where there is none to pick. */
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
  const found = useRemote(`${server}/${workspace}/collections`, () =>
    call('remote.collections', { server, workspace }),
  );
  if (found.problem) return <span className={styles.dim}>{found.problem.message}</span>;
  if (!found.data?.length) return null;
  return (
    <Select
      label={t('Collection')}
      value={value}
      options={[
        { value: '', label: t('Every collection') },
        ...found.data.map((one) => ({ value: one.id, label: namedOr(one.name) })),
      ]}
      onChange={onChange}
    />
  );
}
