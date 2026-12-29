import { type ReactNode, useState } from 'react';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { createPlace } from './create';
import { PlaceExplorer } from './PlaceExplorer';

interface Props {
  title: string;
  description?: ReactNode;
  /** The place preselected. If deleted, start from the collection list. */
  initial: string | null;
  /** While something else is missing, saving is not allowed even with a place chosen. */
  disabled?: boolean;
  submitLabel?: string;
  /** The words in front of the path, "Save to" by default. */
  label?: string;
  onClose: () => void;
  onSubmit: (parent: string) => void;
  children?: ReactNode;
}

/** The dialog asking which collection or folder to save into. */
export function PlaceDialog(props: Props) {
  const { title, description, initial, disabled, onClose, onSubmit, children } = props;
  const { submitLabel = t('Save'), label } = props;
  const [chosen, setChosen] = useState(initial);
  const [creating, setCreating] = useState(false);
  // The open place may be deleted while the dialog is up, so the tree has to be watched.
  const at = useTree(({ nodes }) => (chosen && nodes[chosen] ? chosen : null));
  const go = (id: string | null) => {
    setCreating(false);
    setChosen(id);
  };
  const create = async (name: string) => {
    if (!name) return setCreating(false);
    const made = await createPlace(name, at);
    if (made) go(made);
  };
  return (
    <Dialog
      title={title}
      description={description}
      size="md"
      tall
      submitLabel={submitLabel}
      submitDisabled={disabled || !at}
      onClose={onClose}
      onSubmit={() => at && onSubmit(at)}
      extra={
        <Button variant="ghost" onClick={() => setCreating(true)}>
          {at ? t('New folder') : t('New collection')}
        </Button>
      }
    >
      {children}
      <PlaceExplorer
        at={at}
        onGo={go}
        creating={creating}
        onStart={() => setCreating(true)}
        onCreate={create}
        label={label}
      />
    </Dialog>
  );
}
