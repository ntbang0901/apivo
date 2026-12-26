import { useEffect, useState } from 'react';
import type { EnvChange } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { nodeOf } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Badge, type Tone } from '@/ui/Labels';
import { Banner } from '@/ui/Notice';
import styles from './EnvFileDiff.module.css';
import { fileNameOf, updateFromFile, useEnvFiles } from './envFiles';

const KINDS: Record<EnvChange['kind'], { label: () => string; tone: Tone }> = {
  added: { label: () => t('Thêm'), tone: 'ok' },
  changed: { label: () => t('Đổi'), tone: 'info' },
  removed: { label: () => t('Bỏ, không còn trong file'), tone: 'warn' },
};

export function openDifferences(environment: string): void {
  void openDialog<void>((close) => <EnvFileDiff environment={environment} close={close} />);
}

interface Props {
  environment: string;
  close: () => void;
}

/** File `.env` bây giờ khác gì với giá trị môi trường đang giữ. */
function EnvFileDiff({ environment, close }: Props) {
  const [changes, setChanges] = useState<EnvChange[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const path = useEnvFiles(
    ({ files }) => files.find((file) => file.environment === environment)?.path ?? '',
  );
  useEffect(() => {
    call('envFile.diff', { environment })
      .then(setChanges)
      .catch((error) => setProblem(errorMessage(error)));
  }, [environment]);
  const update = async () => {
    setBusy(true);
    const isDone = await updateFromFile(environment);
    setBusy(false);
    if (isDone) close();
  };
  return (
    <Dialog
      title={t('File {file} đã đổi', { file: fileNameOf(path) })}
      description={t('Cập nhật thì môi trường “{name}” lấy các giá trị mới dưới đây.', {
        name: nodeOf(environment)?.name ?? '',
      })}
      size="md"
      submitLabel={t('Cập nhật')}
      submitDisabled={!changes}
      busy={busy}
      onClose={close}
      onSubmit={() => void update()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {changes?.length === 0 && (
        <p>{t('Giá trị vẫn như cũ, chỉ có chú thích trong file là khác.')}</p>
      )}
      {changes && changes.length > 0 && (
        <ul className={styles.list}>
          {changes.map((change) => (
            <Change key={change.name} change={change} />
          ))}
        </ul>
      )}
    </Dialog>
  );
}

function Change({ change: { name, kind, secret, before, after } }: { change: EnvChange }) {
  const { label, tone } = KINDS[kind];
  return (
    <li className={styles.change}>
      <code className={styles.name}>{name}</code>
      <Badge tone={tone}>{label()}</Badge>
      <span className={styles.values}>
        {secret ? (
          t('Giá trị bí mật nên không hiện ở đây')
        ) : (
          <>
            {before !== null && <del>{before || t('trống')}</del>}
            {after !== null && <ins>{after || t('trống')}</ins>}
          </>
        )}
      </span>
    </li>
  );
}
