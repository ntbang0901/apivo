import { Fragment, type ReactNode, useState } from 'react';
import { create } from 'zustand';
import { t } from '@/i18n';
import { Dialog } from './Dialog';
import { TextField } from './TextField';

interface Opened {
  id: number;
  content: ReactNode;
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
    useDialogs.setState(({ list }) => ({ list: [...list, { id, content }] }));
  });
}

/** Người dùng đang phải trả lời một hộp thoại, nên lệnh khác phải đợi. */
export const isDialogOpen = (): boolean => useDialogs.getState().list.length > 0;

/** Đặt một lần ở gốc của app. */
export function DialogHost() {
  const list = useDialogs((state) => state.list);
  return list.map(({ id, content }) => <Fragment key={id}>{content}</Fragment>);
}

interface ConfirmOptions {
  title: string;
  message?: ReactNode;
  confirmLabel: string;
  danger?: boolean;
}

export async function confirm(options: ConfirmOptions): Promise<boolean> {
  const { title, message, confirmLabel, danger = false } = options;
  const answer = await openDialog<boolean>((close) => (
    <Dialog
      title={title}
      description={message}
      submitLabel={confirmLabel}
      danger={danger}
      onClose={() => close(false)}
      onSubmit={() => close(true)}
    />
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
        autoFocus
        selectOnFocus
      />
    </Dialog>
  );
}
