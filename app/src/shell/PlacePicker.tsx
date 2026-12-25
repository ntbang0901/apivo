import { Folder, FolderPlus, Library, Plus } from 'lucide-react';
import { useId, useRef, useState } from 'react';
import type { TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { blankCollection, blankFolder } from '@/state/blank';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { SearchField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import styles from './PlacePicker.module.css';

interface Props {
  value: string | null;
  onChange: (id: string) => void;
}

/** Chọn collection hoặc folder, và tạo mới ngay tại chỗ. */
export function PlacePicker({ value, onChange }: Props) {
  const { collections, nodes } = useTree();
  const [query, setQuery] = useState('');
  const [creating, setCreating] = useState<'collection' | 'folder' | null>(null);
  const group = useId();
  const all = collections.flatMap((id) => containersIn(id, nodes, 0));
  const shown = query ? all.filter(({ node }) => score(query, node.name) > 0) : all;

  const create = async (name: string) => {
    setCreating(null);
    if (!name) return;
    try {
      const { id } =
        creating === 'folder' && value
          ? await call('item.create', {
              doc: { kind: 'folder', ...blankFolder(name) },
              place: { parent: value },
            })
          : await call('item.create', {
              doc: { kind: 'collection', ...blankCollection(name) },
              place: {},
            });
      onChange(id);
    } catch (error) {
      toastError(t('Chưa tạo được'), error);
    }
  };

  return (
    <fieldset className={styles.picker}>
      <legend className={styles.legend}>{t('Lưu vào')}</legend>
      <SearchField label={t('Tìm collection hoặc folder')} value={query} onChange={setQuery} />
      <div className={styles.list}>
        {shown.map(({ node, depth }) => (
          <label key={node.id} className={styles.row} style={{ paddingLeft: 10 + depth * 16 }}>
            <input
              type="radio"
              className="sr-only"
              name={group}
              checked={value === node.id}
              onChange={() => onChange(node.id)}
            />
            {node.kind === 'collection' ? (
              <Library size={14} aria-hidden />
            ) : (
              <Folder size={14} aria-hidden />
            )}
            {node.name}
          </label>
        ))}
        {all.length === 0 && !creating && (
          <p className={styles.none}>
            {t('Chưa có collection nào. Tạo một cái để lưu request vào.')}
          </p>
        )}
      </div>
      {creating ? (
        <NewName kind={creating} onDone={(name) => void create(name)} />
      ) : (
        <div className={styles.actions}>
          <Button size="sm" icon={Plus} onClick={() => setCreating('collection')}>
            {t('Collection mới')}
          </Button>
          <Button
            size="sm"
            icon={FolderPlus}
            disabled={!value}
            onClick={() => setCreating('folder')}
          >
            {t('Folder mới')}
          </Button>
        </div>
      )}
    </fieldset>
  );
}

function containersIn(
  id: string,
  nodes: Record<string, TreeNode>,
  depth: number,
): { node: TreeNode; depth: number }[] {
  const node = nodes[id];
  if (!node || node.kind === 'request' || node.problem) return [];
  return [
    { node, depth },
    ...node.children.flatMap((child) => containersIn(child, nodes, depth + 1)),
  ];
}

interface NewNameProps {
  kind: 'collection' | 'folder';
  onDone: (name: string) => void;
}

function NewName({ kind, onDone }: NewNameProps) {
  const input = useRef<HTMLInputElement>(null);
  const label = kind === 'collection' ? t('Tên collection mới') : t('Tên folder mới');
  const done = () => onDone(input.current?.value.trim() ?? '');
  return (
    <div className={styles.actions}>
      <input
        ref={input}
        // biome-ignore lint/a11y/noAutofocus: ô này chỉ hiện ra khi người dùng vừa bấm để gõ tên
        autoFocus
        className={styles.name}
        aria-label={label}
        placeholder={label}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key !== 'Enter' && event.key !== 'Escape') return;
          // Đừng để Enter gửi cả hộp thoại, hay Esc đóng nó.
          event.preventDefault();
          event.stopPropagation();
          if (event.key === 'Enter') done();
          else onDone('');
        }}
      />
      <Button size="sm" variant="primary" onClick={done}>
        {t('Tạo')}
      </Button>
    </div>
  );
}
