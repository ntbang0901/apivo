import { Eye, EyeOff } from 'lucide-react';
import { createContext, type ReactNode, use, useState } from 'react';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';

/** The user turned masking off for this whole pane. */
export const ShowSecrets = createContext(false);

interface Props<T> {
  value: T;
  /** The masked version. `null` when there is nothing to mask. */
  masked: T | null;
  children: (shown: T) => ReactNode;
}

/** Shows the masked version with a button to see the real one, in case the screen is shared. */
export function Masked<T>({ value, masked, children }: Props<T>) {
  const [open, setOpen] = useState(false);
  if (use(ShowSecrets) || masked === null) return children(value);
  return (
    <>
      {children(open ? value : masked)}{' '}
      <IconButton
        label={open ? t('Hide value') : t('Show value')}
        icon={open ? EyeOff : Eye}
        size="sm"
        onClick={() => setOpen(!open)}
      />
    </>
  );
}
