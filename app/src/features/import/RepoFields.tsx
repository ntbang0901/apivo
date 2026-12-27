import { type KeyboardEvent, useState } from 'react';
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
  const [asked, setAsked] = useState<string | null>(null);
  const isAsked = asked === address;
  const { value: listed, problem } = useLoaded(isAsked ? address : null, () =>
    call('import.branches', { text: address }),
  );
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
        <SearchSelect
          label={t('Nhánh')}
          search={t('Tìm nhánh')}
          nothing={t('Không thấy nhánh nào')}
          value={value}
          groups={[{ label: t('Nhánh'), options }]}
          onChange={(branch) => pick({ branch })}
          display={value || byDefault}
        />
      </Field>
    );
  }
  return (
    <TextField
      label={t('Nhánh')}
      value={value}
      placeholder={t('nhánh mặc định')}
      error={problem}
      onChange={(next) => pick({ branch: next })}
      onKeyDown={enter}
      action={
        <Button busy={isAsked && !problem} onClick={() => setAsked(address)}>
          {t('Xem các nhánh')}
        </Button>
      }
    />
  );
}
