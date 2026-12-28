import { type ReactNode, useState } from 'react';
import { create } from 'zustand';
import { t } from '@/i18n';
import { Dialog } from './Dialog';
import { Guard } from './Guard';
import { TextField } from './TextField';

interface Opened {
  id: number;
  content: ReactNode;
  close: () => void;
}

const useDialogs = create<{ list: Opened[] }>(() => ({ list: [] }));
let nextId = 0;

/**
 * Mở một hộp thoại từ bất cứ đâu và đợi kết quả. `undefined` khi người dùng đóng mà không chọn gì.
 */
export function openDialog<T>(
  render: (close: (result?: T) => void) => ReactNode,
): Promise<T | undefined> {
  const id = nextId++;
  return new Promise((resolve) => {
    const close = (result?: T) => {
      useDialogs.setState(({ list }) => ({ list: list.filter((dialog) => dialog.id !== id) }));
      resolve(result);
    };
    const content = render(close);
    useDialogs.setState(({ list }) => ({ list: [...list, { id, content, close }] }));
  });
}

/** Người dùng đang phải trả lời một hộp thoại, nên lệnh khác phải đợi. */
export const isDialogOpen = (): boolean => useDialogs.getState().list.length > 0;

interface HostProps {
  /** Một hộp thoại không vẽ được. Nó đã được đóng, với câu trả lời như khi người dùng bỏ qua. */
  onBroken?: (error: unknown) => void;
}

/** Đặt một lần ở gốc của app. */
export function DialogHost({ onBroken }: HostProps) {
  const list = useDialogs((state) => state.list);
  return list.map(({ id, content, close }) => (
    <Guard
      key={id}
      fallback={() => null}
      onError={(error) => {
        close();
        onBroken?.(error);
      }}
    >
      {content}
    </Guard>
  ));
}

interface ConfirmOptions {
  title: string;
  message?: ReactNode;
  /** Below the message, for what is not running text. */
  details?: ReactNode;
  confirmLabel: string;
  danger?: boolean;
}

export async function confirm(options: ConfirmOptions): Promise<boolean> {
  const { title, message, details, confirmLabel, danger = false } = options;
  const answer = await openDialog<boolean>((close) => (
    <Dialog
      title={title}
      description={message}
      submitLabel={confirmLabel}
      danger={danger}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    >
      {details}
    </Dialog>
  ));
  return answer ?? false;
}

interface AskOptions {
  title: string;
  label: string;
  initial?: string;
  placeholder?: string;
  submitLabel?: string;
  /** Trả về lời nhắc khi giá trị chưa dùng được. */
  check?: (value: string) => string | null;
  /** Lời nói thêm về giá trị đang gõ. */
  hint?: (value: string) => string;
}

/** Hỏi một dòng chữ. `null` khi người dùng hủy. */
export async function ask(options: AskOptions): Promise<string | null> {
  const answer = await openDialog<string>((close) => <AskDialog {...options} close={close} />);
  return answer ?? null;
}

function AskDialog({
  title,
  label,
  initial = '',
  placeholder,
  submitLabel,
  check,
  hint,
  close,
}: AskOptions & { close: (value?: string) => void }) {
  const [value, setValue] = useState(initial);
  const problem = value.trim() ? (check?.(value) ?? null) : null;
  return (
    <Dialog
      title={title}
      submitLabel={submitLabel ?? t('Xong')}
      submitDisabled={!value.trim() || problem !== null}
      onClose={() => close()}
      onSubmit={() => close(value.trim())}
    >
      <TextField
        label={label}
        value={value}
        onChange={setValue}
        placeholder={placeholder}
        error={problem}
        hint={hint?.(value)}
        autoFocus
        selectOnFocus
      />
    </Dialog>
  );
}
