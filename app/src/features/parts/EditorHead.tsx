import { Save } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { PlacedInput } from '@/editor/place';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { useShortcut } from '@/shell/shortcuts';
import { useDocs } from '@/state/docs';
import { GLOBALS, nameOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import styles from './EditorHead.module.css';

interface Props {
  id: string;
  icon: ReactNode;
  label: string;
  /** Without it the name is read only, like global variables'. */
  onRename?: ((name: string) => void) | undefined;
  /** The part between the name and the save button. */
  children?: ReactNode;
}

/**
 * The top row of the collection, folder and environment editors: name edited in place and the save button.
 */
export function EditorHead({ id, icon, label, onRename, children }: Props) {
  const open = useDocs(({ docs }) => docs[id]);
  const [text, setText] = useState<string | null>(null);
  const keys = useShortcut('file.save');
  if (!open) return null;
  const name = id === GLOBALS ? nameOf({ id, name: '' }) : open.doc.name;
  const done = () => {
    if (text?.trim() && text !== name) onRename?.(text.trim());
    setText(null);
  };
  return (
    <header className={styles.head}>
      {icon}
      <PlacedInput
        place="/name"
        aria-label={label}
        className={styles.name}
        readOnly={!onRename}
        value={text ?? name}
        placeholder={namedOr('')}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => setText(event.target.value)}
        onBlur={done}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === 'Enter') event.currentTarget.blur();
          if (event.key === 'Escape') setText(null);
        }}
      />
      {children}
      <Button
        size="sm"
        icon={Save}
        disabled={!open.dirty}
        shortcut={keys}
        onClick={() => void save(id)}
      >
        {t('Save')}
      </Button>
    </header>
  );
}
