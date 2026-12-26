import { ChevronRight, MoreHorizontal, Save } from 'lucide-react';
import { useState } from 'react';
import { PlacedInput } from '@/editor/place';
import { t } from '@/i18n';
import { itemMenu } from '@/shell/registry';
import { save, saveAs } from '@/shell/saving';
import { useShortcut } from '@/shell/shortcuts';
import { editDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { useParent } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { pathTo, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { LinkChip } from './linked/LinkChip';
import styles from './RequestHeader.module.css';

/** Đường dẫn trong cây, tên sửa được tại chỗ, và nút lưu. */
export function RequestHeader({ id }: { id: string }) {
  const open = useDocs(({ docs }) => docs[id]);
  const parent = useParent(id);
  const nodes = useTree((state) => state.nodes);
  const saveKeys = useShortcut('file.save');
  const saveAsKeys = useShortcut('file.saveAs');
  if (open?.doc.kind !== 'request') return null;
  const { dirty, saved } = open;
  return (
    <header className={styles.header}>
      <nav aria-label={t('Nằm trong')} className={styles.path}>
        {(parent ? pathTo(parent, nodes) : []).map((node) => (
          <span key={node.id} className={styles.step}>
            <button type="button" className={styles.parent} onClick={() => openItem(node.id)}>
              <ItemName name={node.name} />
            </button>
            <ChevronRight size={12} aria-hidden />
          </span>
        ))}
        <Name value={shownName(open)} onChange={(name) => editDoc<'request'>(id, { name })} />
        <LinkChip id={id} />
      </nav>
      <Button
        size="sm"
        icon={Save}
        disabled={!dirty && saved !== null}
        shortcut={saveKeys}
        onClick={() => void save(id)}
      >
        {t('Lưu')}
      </Button>
      <Menu
        align="end"
        items={() => [
          { label: t('Lưu'), shortcut: saveKeys, onSelect: () => void save(id) },
          {
            label: t('Lưu thành request khác…'),
            shortcut: saveAsKeys,
            onSelect: () => void saveAs(id),
          },
          ...(nodes[id] ? itemMenu([nodes[id]]) : []),
        ]}
      >
        <IconButton label={t('Việc khác với request này')} icon={MoreHorizontal} size="sm" />
      </Menu>
    </header>
  );
}

function Name({ value, onChange }: { value: string; onChange: (name: string) => void }) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text?.trim() && text !== value) onChange(text.trim());
    setText(null);
  };
  return (
    <span className={styles.name} data-text={(text ?? value) || namedOr('')}>
      <PlacedInput
        place="/name"
        aria-label={t('Tên request')}
        value={text ?? value}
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
    </span>
  );
}
