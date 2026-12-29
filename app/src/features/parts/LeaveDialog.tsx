import { useState } from 'react';
import type { LeftVariables } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Checkbox } from '@/ui/Toggle';
import { variableNames } from './leftBehind';

interface Props {
  title: string;
  left: LeftVariables[];
  /** The receiving collection's name. */
  target: string;
  close: (bring?: boolean) => void;
}

/**
 * Asks before moving something using variables the new place lacks. Returns whether to copy variables too, or
 * `undefined` when the user changes their mind.
 */
export const askBeforeLeaving = (props: Omit<Props, 'close'>): Promise<boolean | undefined> =>
  openDialog<boolean>((close) => <LeaveDialog {...props} close={close} />);

function LeaveDialog({ title, left, target, close }: Props) {
  const [bring, setBring] = useState(true);
  return (
    <Dialog
      title={title}
      description={t('Variables in use that “{target}” doesn’t have: {names}.', {
        target,
        names: variableNames(left),
      })}
      submitLabel={t('Move')}
      onClose={() => close()}
      onSubmit={() => close(bring)}
    >
      <Checkbox
        label={t('Copy these variables to “{target}”', { target })}
        checked={bring}
        onChange={setBring}
      />
    </Dialog>
  );
}
