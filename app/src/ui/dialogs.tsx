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

/** Opens a dialog from anywhere and awaits the result. `undefined` when the user closes without choosing. */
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

/** The user has a dialog to answer, so other commands wait. */
export const isDialogOpen = (): boolean => useDialogs.getState().list.length > 0;

interface HostProps {
  /** A dialog failed to draw. It was closed, answered as if the user dismissed it. */
  onBroken?: (error: unknown) => void;
}

/** Placed once at the app root. */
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
  /** Returns a hint while the value is unusable. */
  check?: (value: string) => string | null;
  /** A note about the value being typed. */
  hint?: (value: string) => string;
}

/** Asks for a line of text. `null` when the user cancels. */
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
      submitLabel={submitLabel ?? t('Done')}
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
