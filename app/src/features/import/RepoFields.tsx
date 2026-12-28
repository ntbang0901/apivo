import { GitBranch } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import type { RepoAddress } from '@/engine/api';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { SearchSelect } from '@/ui/SearchSelect';
import { Field, TextField } from '@/ui/TextField';
import styles from './InputStep.module.css';
import { type RepoPick, readRepo, useImport } from './state';

interface Props {
  address: string;
  /** Nhánh và thư mục ghi sẵn trong địa chỉ. */
  found: RepoAddress;
}

const pick = (change: RepoPick) =>
  useImport.setState(({ picked }) => ({ picked: { ...picked, ...change } }));

const enter = ({ key, nativeEvent }: KeyboardEvent) => {
  // Enter lúc đang gõ dấu là để chốt chữ.
  if (key === 'Enter' && !nativeEvent.isComposing) void readRepo();
};

/** Chọn nhánh và thư mục trước khi chép repo về. */
export function RepoFields({ address, found }: Props) {
  const picked = useImport((state) => state.picked);
  const branch = picked.branch ?? found.branch;
  const folder = picked.folder ?? found.folder;
  return (
    <div className={styles.repo}>
      <p className={styles.repoNote}>
        {t('Đây là một repo Git. App chép về bằng git và khóa đăng nhập có sẵn trên máy này.')}
      </p>
      <Branch address={address} value={branch} />
      <TextField
        label={t('Thư mục trong repo')}
        value={folder}
        placeholder={t('cả repo')}
        onChange={(next) => pick({ folder: next })}
        onKeyDown={enter}
      />
      <Button variant="primary" onClick={() => void readRepo()}>
        {t('Tải về')}
      </Button>
    </div>
  );
}

/** Gõ tên nhánh, hoặc hỏi remote rồi chọn trong danh sách. */
function Branch({ address, value }: { address: string; value: string }) {
  // Counted, so asking again after a failure is a new question.
  const [asked, setAsked] = useState({ address: '', times: 0 });
  const isAsked = asked.address === address;
  const { value: listed, problem } = useLoaded(isAsked ? `${asked.times} ${address}` : null, () =>
    call('import.branches', { text: address }),
  );
  const field = useRef<HTMLDivElement>(null);
  const isListed = listed !== null;
  // The button that asked is replaced by the list, so the list takes the keyboard from it.
  useEffect(() => {
    const now = document.activeElement;
    const isAdrift = !now || now === document.body || now.matches('[data-dialog]');
    if (isListed && isAdrift) field.current?.querySelector('button')?.focus();
  }, [isListed]);
  if (listed) {
    const byDefault = listed.default
      ? t('Nhánh mặc định ({name})', { name: listed.default })
      : t('nhánh mặc định');
    const options = [
      { value: '', label: byDefault },
      ...listed.branches.map((name) => ({ value: name, label: name })),
    ];
    return (
      <Field id="import-branch" label={t('Nhánh')}>
        <div ref={field} className={styles.branch}>
          <SearchSelect
            label={t('Nhánh')}
            search={t('Tìm nhánh')}
            nothing={t('Không thấy nhánh nào')}
            value={value}
            groups={[{ label: t('Nhánh'), options }]}
            onChange={(branch) => pick({ branch })}
            display={value || byDefault}
          />
        </div>
      </Field>
    );
  }
  return (
    <>
      <TextField
        label={t('Nhánh')}
        value={value}
        placeholder={t('nhánh mặc định')}
        aria-invalid={problem ? true : undefined}
        aria-describedby={problem ? 'import-branch-problem' : undefined}
        onChange={(next) => pick({ branch: next })}
        onKeyDown={enter}
        action={
          <Button
            icon={GitBranch}
            busy={isAsked && !problem}
            onClick={() => setAsked(({ times }) => ({ address, times: times + 1 }))}
          >
            {t('Xem các nhánh')}
          </Button>
        }
      />
      {/* As wide as the row: under its own field it would push the fields out of line. */}
      {problem && (
        <p id="import-branch-problem" role="alert" className={styles.repoProblem}>
          {problem}
        </p>
      )}
    </>
  );
}
