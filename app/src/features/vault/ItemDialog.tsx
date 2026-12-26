import { useId, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { readVault, useVault, useVaultItems, type VaultDraft, withVault } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { SecretField } from '@/ui/SecretField';
import { Field, TextField } from '@/ui/TextField';
import { tellKept } from '../parts/keepInVault';
import { readValue } from '../parts/vaultValue';
import styles from './dialogs.module.css';
import { domainsIn, freeName } from './rows';

/** Bằng `SHORTEST` trong phần ruột: che một chữ ngắn hơn thế thì che nhầm khắp nơi. */
const MASKED_FROM = 4;

/** Tên của mục vừa thêm, hoặc `null` khi người dùng đổi ý. */
export async function addItem({ name = '', ...draft }: VaultDraft = {}): Promise<string | null> {
  if (!useVault.getState().items) await readVault();
  const free = freeName(name, useVault.getState().items ?? []);
  const added = await openDialog<string>((close) => (
    <ItemDialog draft={{ ...draft, name: free }} close={close} />
  ));
  return added ?? null;
}

/** `uses` là số chỗ trong workspace đang viết tên của mục này. */
export async function editItem(item: VaultItemView, uses: number): Promise<void> {
  await openDialog<string>((close) => <ItemDialog item={item} uses={uses} close={close} />);
}

interface Props {
  item?: VaultItemView;
  uses?: number;
  draft?: VaultDraft;
  close: (name?: string) => void;
}

function ItemDialog({ item, uses = 0, draft = {}, close }: Props) {
  const [name, setName] = useState(item?.name ?? draft.name ?? '');
  /** `null` khi chưa đụng tới, để lưu lại không ghi đè giá trị đang có. */
  const [value, setValue] = useState<string | null>(draft.value ?? null);
  const [read, setRead] = useState('');
  const [seen, setSeen] = useState(false);
  const [note, setNote] = useState(item?.note ?? '');
  const [domains, setDomains] = useState((item?.domains ?? []).join('\n'));
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const domainsId = useId();
  const others = useVaultItems().filter(({ id }) => id !== item?.id);
  const typed = name.trim().normalize();
  const nameProblem = /[{}]/.test(name)
    ? t('Tên không được có dấu ngoặc nhọn')
    : others.some((one) => one.name === typed)
      ? t('Trong két đã có mục tên này')
      : null;

  const show = async (next: boolean) => {
    if (next && item?.hasValue && value === null && !read) {
      const saved = await readValue(item);
      if (saved === null) return;
      setRead(saved);
    }
    setSeen(next);
  };

  const save = async (): Promise<string | undefined> => {
    const fields = { name: typed, note, domains: domainsIn(domains) };
    if (!item) {
      await call('vault.add', { ...fields, ...(value ? { value } : {}) });
      return typed;
    }
    // Danh sách máy phải có tác dụng trước khi giá trị mới dùng được.
    await call('vault.change', { id: item.id, ...fields });
    if (value !== null) await call('vault.setValue', { id: item.id, value });
    return typed;
  };
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const saved = await withVault(save);
      if (saved === undefined) return;
      // Thêm từ một ô nhập thì ô đó tự có chỗ lấy, không cần chỉ cách viết nữa.
      if (!item && !draft.name && draft.value === undefined) {
        tellKept(saved);
      }
      close(saved);
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  const isRenamed = item !== undefined && uses > 0 && typed !== item.name;
  return (
    <Dialog
      title={item ? t('Sửa “{name}”', { name: item.name }) : t('Thêm vào két')}
      submitLabel={item ? t('Lưu') : t('Thêm')}
      submitDisabled={!typed || nameProblem !== null}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      <TextField
        label={t('Tên')}
        value={name}
        onChange={setName}
        error={nameProblem}
        hint={
          isRenamed
            ? t('{count} chỗ trong workspace này còn viết tên cũ, phải sửa lại theo.', {
                count: uses,
              })
            : undefined
        }
        placeholder={t('ví dụ Khóa Stripe')}
        selectOnFocus={!item}
        {...(item || draft.name ? {} : { 'data-first-focus': true })}
      />
      <SecretField
        label={t('Giá trị')}
        value={value ?? (seen ? read : '')}
        onChange={(next) => setValue(next)}
        seen={seen}
        onSeen={(next) => void show(next)}
        hint={
          value !== null && value.length > 0 && value.length < MASKED_FROM
            ? t(
                'Ngắn hơn {count} ký tự thì app không che được trong lịch sử, console và kết quả gửi.',
                { count: MASKED_FROM },
              )
            : undefined
        }
        firstFocus={Boolean(!item && draft.name && !draft.value)}
        placeholder={
          item?.hasValue && value === null
            ? t('Đang có giá trị. Gõ vào đây để thay.')
            : t('Để trống rồi điền sau cũng được')
        }
      />
      <Field
        id={domainsId}
        label={t('Chỉ gửi tới')}
        hint={t(
          'Mỗi dòng một máy, viết như api.example.com hoặc *.example.com, thêm cổng nếu cần. Để trống là gửi tới máy nào cũng được.',
        )}
      >
        <textarea
          id={domainsId}
          rows={Math.min(6, Math.max(2, domains.split('\n').length))}
          value={domains}
          spellCheck={false}
          placeholder="api.example.com"
          className={styles.lines}
          onChange={(event) => setDomains(event.target.value)}
        />
      </Field>
      <TextField
        label={t('Ghi chú')}
        value={note}
        onChange={setNote}
        placeholder={t('Lấy ở đâu, của ai, khi nào hết hạn')}
      />
    </Dialog>
  );
}
