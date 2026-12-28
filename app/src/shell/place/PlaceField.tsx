import { FolderPlus, Plus } from 'lucide-react';
import { useState } from 'react';
import type { Places } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { createPlace } from './create';
import { PlaceExplorer } from './PlaceExplorer';
import styles from './PlaceExplorer.module.css';

/** `value` khi người dùng chọn collection chưa được tạo ở workspace khác. */
export const TO_BE_MADE = 'moi';

interface Elsewhere {
  places: Places;
  /** Tên của collection sẽ được tạo ở đó, đứng trong danh sách như đã có. */
  made: string | null;
  /** Đặt tên xong là chọn luôn nó, tức `value` phải thành `TO_BE_MADE`. */
  onMake: (name: string) => void;
}

interface Props {
  value: string | null;
  onChange: (id: string | null) => void;
  label: string;
  without?: string[];
  elsewhere?: Elsewhere | undefined;
}

/** Chọn chỗ đặt ngay giữa một hộp thoại còn hỏi điều khác, và tạo mới tại chỗ. */
export function PlaceField({ value, onChange, label, without, elsewhere }: Props) {
  const [creating, setCreating] = useState(false);
  const here = useTree(({ nodes }) => nodes);
  const places = elsewhere && withMade(elsewhere);
  const at = value && (places?.nodes ?? here)[value] ? value : null;
  const go = (id: string | null) => {
    setCreating(false);
    onChange(id);
  };
  const create = async (name: string) => {
    setCreating(false);
    if (!name) return;
    if (elsewhere) return elsewhere.onMake(name);
    const made = await createPlace(name, at);
    if (made) go(made);
  };
  return (
    <div className={styles.field}>
      <PlaceExplorer
        at={at}
        onGo={go}
        creating={creating}
        onStart={() => setCreating(true)}
        onCreate={(name) => void create(name)}
        label={label}
        places={places}
        without={without}
      />
      {/* Workspace khác chỉ tạo được collection, không tạo được folder bên trong. */}
      {!(elsewhere && at) && (
        <Button size="sm" icon={at ? FolderPlus : Plus} onClick={() => setCreating(true)}>
          {at ? t('Folder mới') : t('Collection mới')}
        </Button>
      )}
    </div>
  );
}

function withMade({ places, made }: Elsewhere): Places {
  if (!made) return places;
  const node = {
    id: TO_BE_MADE,
    kind: 'collection' as const,
    name: t('{name} (sẽ được tạo)', { name: made }),
    parent: null,
    children: [],
    method: null,
    color: null,
    problem: null,
  };
  return {
    collections: [...places.collections, TO_BE_MADE],
    nodes: { ...places.nodes, [TO_BE_MADE]: node as never },
  };
}
