import { useId, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { readVault, useVault, useVaultItems, type VaultDraft } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { SecretField } from '@/ui/SecretField';
import { Field, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { tellKept } from '../parts/keepInVault';
import { readValue } from '../parts/vaultValue';
import styles from './dialogs.module.css';
import { domainsIn, freeName } from './rows';
import { withStore } from './stores/actions';
import { LinkFields } from './stores/LinkFields';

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

/** Chỗ giá trị nằm. */
type Source = 'here' | 'store';

/** `uses` là số chỗ trong workspace đang viết tên của mục này. */
export async function editItem(item: VaultItemView, uses: number): Promise<void> {
  await openDialog<string>((close) => <ItemDialog item={item} uses={uses} close={close} />);
}

/** Không hỏi đăng nhập: mục đã lưu, đây chỉ là lời nhắc. */
async function tryNow(name: string, store: string, place: string): Promise<void> {
  try {
    const { length, fields } = await call('vault.tryPlace', { store, place });
    if (length !== null) return;
    toast(t('Đã lưu “{name}” nhưng chưa chọn trường nào', { name }), {
      kind: 'warn',
      description: t('Secret này có nhiều trường: {fields}. Sửa mục để chọn một.', {
        fields: fields.join(', '),
      }),
      timeout: 20_000,
    });
  } catch (error) {
    toast(t('Đã lưu “{name}” nhưng chưa lấy thử được', { name }), {
      kind: 'warn',
      description: errorMessage(error),
      timeout: 20_000,
    });
  }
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
  const [source, setSource] = useState<Source>(item?.store || draft.external ? 'store' : 'here');
  const [store, setStore] = useState(item?.store ?? null);
  const [place, setPlace] = useState(item?.place ?? '');
  const isLinked = source === 'store';
  /** Mục đang lấy từ kho thì ở máy không giữ gì để xem. */
  const hasKept = Boolean(item?.hasValue && !item.store);
  const [read, setRead] = useState('');
  const [seen, setSeen] = useState(false);
  const [note, setNote] = useState(item?.note ?? '');
  const [domains, setDomains] = useState((item?.domains ?? []).join('\n'));
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const domainsId = useId();
  const sourceId = useId();
  const others = useVaultItems().filter(({ id }) => id !== item?.id);
  const typed = name.trim().normalize();
  const nameProblem = /[{}]/.test(name)
    ? t('Tên không được có dấu ngoặc nhọn')
    : others.some((one) => one.name === typed)
      ? t('Trong két đã có mục tên này')
      : null;

  const show = async (next: boolean) => {
    if (next && item && hasKept && value === null && !read) {
      const saved = await readValue(item);
      if (saved === null) return;
      setRead(saved);
    }
    setSeen(next);
  };

  const save = async (): Promise<string | undefined> => {
    const fields = { name: typed, note, domains: domainsIn(domains) };
    if (isLinked) {
      await call('vault.link', {
        ...fields,
        ...(item ? { id: item.id } : {}),
        store: store ?? '',
        place,
      });
      return typed;
    }
    if (!item) {
      await call('vault.add', { ...fields, ...(value ? { value } : {}) });
      return typed;
    }
    // Danh sách máy phải có tác dụng trước khi giá trị mới dùng được.
    await call('vault.change', { id: item.id, ...fields });
    // Để trống ô giá trị của mục đang lấy từ kho là gỡ liên kết.
    if (value !== null || item.store) {
      await call('vault.setValue', { id: item.id, value: value ?? '' });
    }
    return typed;
  };
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const saved = await withStore(save);
      if (saved === undefined) return;
      // Thử lấy ngay, để chỗ viết sai lộ ra bây giờ chứ không phải lúc gửi.
      if (isLinked && store) void tryNow(saved, store, place);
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
      submitDisabled={!typed || nameProblem !== null || (isLinked && (!store || !place.trim()))}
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
      <Field id={sourceId} label={t('Giá trị nằm ở')}>
        <span id={sourceId}>
          <Segmented
            label={t('Giá trị nằm ở')}
            value={source}
            options={[
              { value: 'here', label: t('Trong két') },
              { value: 'store', label: t('Kho ngoài') },
            ]}
            onChange={setSource}
          />
        </span>
      </Field>
      {isLinked ? (
        <>
          {hasKept && (
            <Banner kind="warn">{t('Giá trị đang giữ trong két sẽ bị xóa khi lưu.')}</Banner>
          )}
          <LinkFields store={store} place={place} onStore={setStore} onPlace={setPlace} />
        </>
      ) : (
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
            hasKept && value === null
              ? t('Đang có giá trị. Gõ vào đây để thay.')
              : t('Để trống rồi điền sau cũng được')
          }
        />
      )}
      <Field
        id={domainsId}
        label={t('Chỉ gửi tới')}
        hint={
          isLinked && !domains.trim()
            ? t('Nên điền: giá trị lấy từ kho chỉ được gửi tới những máy này.')
            : t(
                'Mỗi dòng một máy, viết như api.example.com hoặc *.example.com, thêm cổng nếu cần. Để trống là gửi tới máy nào cũng được.',
              )
        }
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
