import { Folder, FolderPlus, Library, type LucideIcon, Plus } from 'lucide-react';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import type { Places, TreeNode } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { score } from '@/search/match';
import { blankCollection, blankFolder } from '@/state/blank';
import { isGroup, nodeOf, useTree, whenTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ItemName } from '@/ui/ItemName';
import { SearchField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import styles from './PlacePicker.module.css';

interface Props {
  value: string | null;
  onChange: (id: string) => void;
  label?: string;
  /** Những phần tử không chọn được làm chỗ đặt, kể cả mọi thứ bên trong. */
  without?: string[];
  /** Chọn trong một workspace khác workspace đang mở. */
  elsewhere?: Elsewhere;
}

interface Elsewhere {
  places: Places;
  /** Tên của collection sẽ được tạo ở đó, đứng trong danh sách như đã có. */
  made: string | null;
  /** Đặt tên xong là chọn luôn nó, tức `value` phải thành `TO_BE_MADE`. */
  onMake: (name: string) => void;
}

/** `value` khi người dùng chọn collection chưa được tạo ở workspace khác. */
export const TO_BE_MADE = 'moi';

/** Chọn collection hoặc folder, và tạo mới ngay tại chỗ. */
export function PlacePicker({ value, onChange, label, without = [], elsewhere }: Props) {
  const here = useTree();
  const { collections } = elsewhere?.places ?? here;
  const nodes = (elsewhere?.places.nodes ?? here.nodes) as Record<string, TreeNode>;
  const [query, setQuery] = useState('');
  const [creating, setCreating] = useState<'collection' | 'folder' | null>(null);
  const group = useId();
  const all = collections.flatMap((id) => containersIn(id, nodes, 0, without));
  const shown = query ? all.filter(({ node }) => score(query, node.name) > 0) : all;

  const create = async (name: string) => {
    setCreating(null);
    if (!name) return;
    if (elsewhere) return elsewhere.onMake(name);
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
      await whenTree(() => Boolean(nodeOf(id)));
      // Đang tìm chữ khác thì cái vừa tạo bị lọc mất.
      setQuery('');
      onChange(id);
    } catch (error) {
      toastError(t('Chưa tạo được'), error);
    }
  };

  return (
    <fieldset className={styles.picker}>
      <legend className={styles.legend}>{label ?? t('Lưu vào')}</legend>
      <SearchField label={t('Tìm collection hoặc folder')} value={query} onChange={setQuery} />
      <div className={styles.list}>
        {elsewhere?.made && (
          <PlaceRow
            icon={Library}
            group={group}
            isChosen={value === TO_BE_MADE}
            onChoose={() => onChange(TO_BE_MADE)}
          >
            {t('{name} (sẽ được tạo)', { name: elsewhere.made })}
          </PlaceRow>
        )}
        {shown.map(({ node, depth }) => (
          <PlaceRow
            key={node.id}
            depth={depth}
            icon={node.kind === 'collection' ? Library : Folder}
            group={group}
            isChosen={value === node.id}
            onChoose={() => onChange(node.id)}
          >
            <ItemName name={node.name} />
          </PlaceRow>
        ))}
        {all.length > 0 && shown.length === 0 && (
          <p className={styles.none}>{t('Không tìm thấy gì khớp')}</p>
        )}
        {all.length === 0 && !creating && !elsewhere?.made && (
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
          {!elsewhere && (
            <Button
              size="sm"
              icon={FolderPlus}
              disabled={!value}
              onClick={() => setCreating('folder')}
            >
              {t('Folder mới')}
            </Button>
          )}
        </div>
      )}
    </fieldset>
  );
}

interface PlaceRowProps {
  icon: LucideIcon;
  depth?: number;
  group: string;
  isChosen: boolean;
  onChoose: () => void;
  children: ReactNode;
}

const PlaceRow = ({
  icon: Icon,
  depth = 0,
  group,
  isChosen,
  onChoose,
  children,
}: PlaceRowProps) => {
  const row = useRef<HTMLLabelElement>(null);
  useEffect(() => {
    if (isChosen) row.current?.scrollIntoView({ block: 'nearest' });
  }, [isChosen]);
  return (
    <label ref={row} className={styles.row} style={{ paddingLeft: 10 + depth * 16 }}>
      <input type="radio" className="sr-only" name={group} checked={isChosen} onChange={onChoose} />
      <Icon size={14} aria-hidden />
      <span className={styles.place}>{children}</span>
    </label>
  );
};

function containersIn(
  id: string,
  nodes: Record<string, TreeNode>,
  depth: number,
  without: string[],
): { node: TreeNode; depth: number }[] {
  const node = nodes[id];
  if (!node || !isGroup(node.kind) || node.problem || without.includes(id)) return [];
  return [
    { node, depth },
    ...node.children.flatMap((child) => containersIn(child, nodes, depth + 1, without)),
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
