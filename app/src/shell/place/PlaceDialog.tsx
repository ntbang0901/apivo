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
  /** Nơi mở sẵn. Đã bị xóa thì bắt đầu từ danh sách collection. */
  initial: string | null;
  /** Còn thiếu gì khác thì chưa cho lưu, dù đã chọn chỗ. */
  disabled?: boolean;
  submitLabel?: string;
  /** The words in front of the path, "Save to" by default. */
  label?: string;
  onClose: () => void;
  onSubmit: (parent: string) => void;
  children?: ReactNode;
}

/** Hộp hỏi lưu vào collection hay folder nào. */
export function PlaceDialog(props: Props) {
  const { title, description, initial, disabled, onClose, onSubmit, children } = props;
  const { submitLabel = t('Lưu'), label } = props;
  const [chosen, setChosen] = useState(initial);
  const [creating, setCreating] = useState(false);
  // Nơi đang mở có thể bị xóa trong lúc hộp còn đó, nên phải theo dõi cây.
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
          {at ? t('Folder mới') : t('Collection mới')}
        </Button>
      }
    >
      {children}
      <PlaceExplorer
        at={at}
        onGo={go}
        creating={creating}
        onStart={() => setCreating(true)}
        onCreate={(name) => void create(name)}
        label={label}
      />
    </Dialog>
  );
}
