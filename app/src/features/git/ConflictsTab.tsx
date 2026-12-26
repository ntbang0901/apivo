import { FileCode, GitMerge } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ConflictSide, GitConflict } from '@/engine/api';
import { call } from '@/engine/client';
import { partName } from '@/features/parts/changes/describe';
import { openFile } from '@/features/parts/openFile';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { during } from './actions';
import styles from './git.module.css';
import { refresh, useGit } from './state';

const resolving = (work: () => Promise<unknown>) => during('merge', t('Chưa ghép được'), work);

/** Xong hết thì tạo commit ghép, hoặc đi tiếp phần rebase còn lại. */
async function finish(): Promise<void> {
  const done = await during('merge', t('Chưa hoàn tất được'), () => call('git.finish'));
  if (!done) return;
  toast(done.value.left ? t('Còn xung đột ở commit tiếp theo') : t('Đã ghép xong'), {
    kind: done.value.left ? 'warn' : 'ok',
  });
}

/** Một phần tử hai bên sửa khác nhau. Mỗi trường một lựa chọn. */
function Conflict({ conflict }: { conflict: GitConflict }) {
  const [choices, setChoices] = useState<Record<string, ConflictSide>>({});
  const busy = useGit((state) => state.busy !== null);
  const { key, name, path, fields, deleted, whole, hidden } = conflict;
  const byField = !whole && !deleted && fields.length > 0;
  const chosen = fields.every((field) => choices[field.part]);
  const take = (side: ConflictSide) =>
    void resolving(() => call('git.resolve', { key, choices: {}, side }));
  return (
    <section className={styles.conflict} aria-label={name}>
      <h3 className={styles.title}>{name}</h3>
      <p className={styles.path}>{path}</p>
      {deleted && (
        <p>
          {deleted === 'theirs'
            ? t('Bên kia đã xóa mục này, còn bạn vẫn sửa nó.')
            : t('Bạn đã xóa mục này, còn bên kia vẫn sửa nó.')}
        </p>
      )}
      {whole && !deleted && <p>{t('Không tách theo trường được: chọn cả bản, hoặc sửa tay.')}</p>}
      {hidden && <p className={styles.hint}>{t('Giá trị bí mật được che đi.')}</p>}
      {byField &&
        fields.map((field) => (
          <fieldset key={field.part} className={styles.field}>
            <legend>{partName(field.part)}</legend>
            {(['mine', 'theirs'] as const).map((side) => (
              <label key={side} className={styles.side} data-chosen={choices[field.part] === side}>
                <span className={styles.check}>
                  <input
                    type="radio"
                    name={`${key} ${field.part}`}
                    checked={choices[field.part] === side}
                    onChange={() => setChoices({ ...choices, [field.part]: side })}
                  />
                  {side === 'mine' ? t('Của tôi') : t('Của bên kia')}
                </span>
                <pre className={styles.value}>{field[side] || t('(để trống)')}</pre>
              </label>
            ))}
          </fieldset>
        ))}
      <div className={styles.buttons}>
        {byField && (
          <Button
            variant="primary"
            disabled={!chosen || busy}
            onClick={() => void resolving(() => call('git.resolve', { key, choices }))}
          >
            {t('Ghép theo lựa chọn')}
          </Button>
        )}
        <Button disabled={busy} onClick={() => take('mine')}>
          {deleted === 'mine' ? t('Giữ việc xóa') : t('Lấy cả bản của tôi')}
        </Button>
        <Button disabled={busy} onClick={() => take('theirs')}>
          {deleted === 'theirs' ? t('Xóa theo bên kia') : t('Lấy cả bản của bên kia')}
        </Button>
        {!deleted && (
          <>
            <Button variant="ghost" icon={FileCode} onClick={() => openFile(path)}>
              {t('Sửa tay')}
            </Button>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => void resolving(() => call('git.markResolved', { key }))}
            >
              {t('Đã sửa xong')}
            </Button>
          </>
        )}
      </div>
    </section>
  );
}

export function ConflictsTab() {
  const operation = useGit((state) => state.status?.operation ?? null);
  const reads = useGit((state) => state.reads);
  const outside = useGit((state) => state.status?.conflictsOutside ?? 0);
  const problem = useGit(({ problem }) => (problem?.step === 'merge' ? problem : null));
  const busy = useGit((state) => state.busy !== null);
  useEffect(() => void refresh(), []);
  const conflicts = useRefreshed(reads ? `conflicts ${reads}` : null, () => call('git.conflicts'));
  const list = conflicts.value;
  return (
    <div className={styles.page}>
      {problem && (
        <Banner kind="error">
          {problem.title}. {problem.message}
        </Banner>
      )}
      {conflicts.problem && <Banner kind="error">{conflicts.problem}</Banner>}
      {list?.map((conflict) => (
        <Conflict key={conflict.key} conflict={conflict} />
      ))}
      {list && !list.length && operation && outside > 0 && (
        <EmptyState
          icon={GitMerge}
          title={t('Còn {count} file xung đột ở ngoài workspace', { count: outside })}
          actions={
            <>
              <Button variant="primary" onClick={() => typeInTerminal('git status')}>
                {t('Xem trong terminal')}
              </Button>
              <Button onClick={() => void refresh()}>{t('Đọc lại')}</Button>
            </>
          }
        >
          {t(
            'App không sửa file ngoài workspace. Sửa chúng bằng công cụ khác rồi chạy git add, sau đó quay lại đây để hoàn tất.',
          )}
        </EmptyState>
      )}
      {list && !list.length && !(operation && outside > 0) && (
        <EmptyState
          icon={GitMerge}
          title={operation ? t('Đã giải quyết hết xung đột') : t('Không có gì đang ghép')}
          actions={
            operation ? (
              <Button variant="primary" busy={busy} onClick={() => void finish()}>
                {t('Hoàn tất ghép')}
              </Button>
            ) : undefined
          }
        >
          {operation ? t('Bấm hoàn tất để tạo commit ghép.') : undefined}
        </EmptyState>
      )}
    </div>
  );
}

export function ConflictsLabel() {
  return (
    <>
      <GitMerge size={14} aria-hidden />
      <span>{t('Xung đột')}</span>
    </>
  );
}
