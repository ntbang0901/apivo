import type { GrpcDefinition } from '@/engine/api';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import styles from './Definition.module.css';
import { DefinitionEditor } from './DefinitionEditor';

/** Định nghĩa dùng chung cho mọi request gRPC trong một collection hay folder. */
export function GroupSection({ id }: { id: string }) {
  const doc = useDoc<'collection' | 'folder'>(id);
  if (!doc) return null;
  const change = (definition: GrpcDefinition | null) =>
    editDoc<'folder'>(id, { grpc: { definition } });
  return (
    <div className={styles.section}>
      <p className={styles.hint}>
        {t('Request gRPC bên trong chưa đặt riêng thì dùng định nghĩa này.')}
      </p>
      <DefinitionEditor
        value={doc.grpc?.definition ?? null}
        onChange={change}
        above={t('Cấp này không đặt gì')}
        problems={[]}
      />
    </div>
  );
}
