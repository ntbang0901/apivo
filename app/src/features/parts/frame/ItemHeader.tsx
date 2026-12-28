import { ArrowRightLeft, ChevronDown, ChevronRight, Save } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { PlacedInput } from '@/editor/place';
import { t } from '@/i18n';
import { ItemIcon, iconNode } from '@/shell/ItemIcon';
import { itemMenu } from '@/shell/registry';
import { save, saveAs } from '@/shell/saving';
import { useShortcut } from '@/shell/shortcuts';
import { editDoc, useDocs } from '@/state/docs';
import { shownName } from '@/state/drafts';
import { useParent } from '@/state/inherited';
import { openItem } from '@/state/tabs';
import { isItem, pathTo, useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import styles from './ItemHeader.module.css';
import { ShareButtons } from './ShareButtons';

/** Loại mục, đường dẫn trong cây, tên sửa được tại chỗ, các nút lưu và chia sẻ. */
export function ItemHeader({ id, badge }: { id: string; badge?: ReactNode }) {
  const open = useDocs(({ docs }) => docs[id]);
  const parent = useParent(id);
  const nodes = useTree((state) => state.nodes);
  const saveKeys = useShortcut('file.save');
  const saveAsKeys = useShortcut('file.saveAs');
  if (!open || !isItem(open.doc.kind)) return null;
  const { dirty, saved } = open;
  const isRequest = open.doc.kind === 'request';
  return (
    <header className={styles.header}>
      <span className={styles.kind}>
        {isRequest ? <ArrowRightLeft {...ICON} aria-hidden /> : <ItemIcon node={iconNode(open)} />}
      </span>
      <nav aria-label={t('Located in')} className={styles.path}>
        {(parent ? pathTo(parent, nodes) : []).map((node) => (
          <span key={node.id} className={styles.step}>
            <button type="button" className={styles.parent} onClick={() => openItem(node.id)}>
              <ItemName name={node.name} />
            </button>
            <ChevronRight size={12} aria-hidden />
          </span>
        ))}
        <Name
          label={isRequest ? t('Request name') : t('Item name')}
          value={shownName(open)}
          onChange={(name) => editDoc<'request'>(id, { name })}
        />
        {badge}
      </nav>
      <Button
        size="sm"
        variant="ghost"
        icon={Save}
        disabled={!dirty && saved !== null}
        shortcut={saveKeys}
        onClick={() => void save(id)}
      >
        {t('Save')}
      </Button>
      <span className={styles.divider} />
      <Menu
        align="end"
        items={() => [
          { label: t('Save'), shortcut: saveKeys, onSelect: () => void save(id) },
          {
            label: isRequest ? t('Save as another request…') : t('Save as another item…'),
            shortcut: saveAsKeys,
            onSelect: () => void saveAs(id),
          },
          ...(nodes[id] ? itemMenu([nodes[id]]) : []),
        ]}
      >
        <IconButton
          label={isRequest ? t('More actions for this request') : t('More actions for this item')}
          icon={ChevronDown}
          size="sm"
        />
      </Menu>
      <ShareButtons id={id} />
    </header>
  );
}

const ICON = { size: 16, strokeWidth: 1.2, absoluteStrokeWidth: true };

interface NameProps {
  label: string;
  value: string;
  onChange: (name: string) => void;
}

function Name({ label, value, onChange }: NameProps) {
  const [text, setText] = useState<string | null>(null);
  const done = () => {
    if (text?.trim() && text !== value) onChange(text.trim());
    setText(null);
  };
  return (
    <span className={styles.name} data-text={(text ?? value) || namedOr('')}>
      <PlacedInput
        place="/name"
        aria-label={label}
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
