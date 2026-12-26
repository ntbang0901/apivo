import { type ReactNode, useEffect, useState } from 'react';
import type { KnownWorkspace, RemovalPlan } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { writeNow } from '@/state/later';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Checkbox } from '@/ui/Toggle';
import styles from './RemoveWorkspace.module.css';

interface Props {
  known: Pick<KnownWorkspace, 'id' | 'name' | 'path'>;
  close: () => void;
}

/** Nói đúng những gì sẽ mất rồi mới xóa. */
export function RemoveWorkspace({ known: { id, name, path }, close }: Props) {
  const [plan, setPlan] = useState<RemovalPlan | null>(null);
  const [takeOthers, setTakeOthers] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    // Chữ vừa gõ phải được đếm vào số nháp sẽ mất.
    writeNow()
      .then(() => call('workspace.removal', { id }))
      .then(setPlan)
      .catch((error) => setProblem(errorMessage(error)));
  }, [id]);

  const whole = plan !== null && !plan.onlyEntries && (plan.others.length === 0 || takeOthers);
  const submit = async () => {
    setBusy(true);
    try {
      await call('workspace.remove', { id, whole });
      close();
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Xóa workspace {name}?', { name })}
      size="md"
      danger
      submitLabel={t('Chuyển vào thùng rác')}
      submitDisabled={!plan?.canTrash}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
      extra={<Button onClick={() => void platform.reveal(path)}>{t('Xem trong thư mục')}</Button>}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {!plan && !problem && <Spinner />}
      {plan && !plan.canTrash && (
        <Banner kind="warn">
          {t(
            'App chưa dùng được thùng rác của máy này. Hãy tự xóa thư mục, rồi bỏ workspace khỏi danh sách.',
          )}
        </Banner>
      )}
      {plan && (
        <div className={styles.plan}>
          <Folder plan={plan} whole={whole} />
          {plan.others.length > 0 && !plan.onlyEntries && (
            <Checkbox
              label={t('Xóa cả {count} thứ khác trong thư mục: {names}', {
                count: plan.others.length,
                names: listed(plan.others),
              })}
              checked={takeOthers}
              onChange={setTakeOthers}
            />
          )}
          <Local plan={plan} />
        </div>
      )}
    </Dialog>
  );
}

const SHOWN = 6;

function listed(names: string[]): string {
  const shown = names.slice(0, SHOWN).join(', ');
  const more = names.length - SHOWN;
  return more > 0 ? t('{names} và {more} thứ nữa', { names: shown, more }) : shown;
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.part}>
      <h3>{title}</h3>
      {children}
    </section>
  );
}

function Folder({ plan, whole }: { plan: RemovalPlan; whole: boolean }) {
  return (
    <Part title={t('Vào thùng rác của máy, lấy lại được từ đó')}>
      <p className={`mono selectable ${styles.path}`}>
        {whole ? plan.path : `${plan.path}/{${plan.entries.join(', ')}}`}
      </p>
      <ul>
        {whole && plan.hasHistory && <li>{t('Gồm cả lịch sử Git nằm trong thư mục này.')}</li>}
        {whole && plan.companions.length > 0 && (
          <li>{t('Gồm cả {names}.', { names: plan.companions.join(', ') })}</li>
        )}
        {plan.changes ? <li>{t('{count} file chưa commit.', { count: plan.changes })}</li> : null}
        {!whole && plan.others.length > 0 && (
          <li>{t('Giữ nguyên: {names}', { names: listed(plan.others) })}</li>
        )}
        {plan.onlyEntries && (
          <li>{t('Chỉ xóa phần do app tạo ra, vì {reason}.', { reason: plan.onlyEntries })}</li>
        )}
      </ul>
    </Part>
  );
}

function Local({ plan: { data } }: { plan: RemovalPlan }) {
  const lost = [
    data.secrets && t('{count} giá trị bí mật', { count: data.secrets }),
    data.drafts && t('{count} bản nháp chưa lưu', { count: data.drafts }),
    data.history && t('{count} dòng lịch sử', { count: data.history }),
    data.trash && t('{count} mục trong thùng rác của app', { count: data.trash }),
  ].filter((line) => typeof line === 'string');
  return (
    <Part title={t('Mất hẳn khỏi máy này')}>
      {lost.length > 0 ? (
        <ul>
          {lost.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ) : (
        <p>{t('Không có giá trị bí mật, nháp hay lịch sử nào.')}</p>
      )}
    </Part>
  );
}
