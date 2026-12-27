import { EditorHead } from '@/features/parts/EditorHead';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { Parts } from '@/shell/Parts';
import { contributions } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { editDoc, useDoc } from '@/state/docs';
import { SectionBar, useOpenSection } from '../parts/sections';
import styles from './GroupEditor.module.css';

type GroupKind = 'collection' | 'folder';

/** Khung sửa collection và folder. Những gì đặt ở đây được mọi request bên trong dùng chung. */
export function GroupEditor({ id }: { id: string }) {
  const kind = useDoc<GroupKind>(id)?.kind;
  return kind ? <Editor key={kind} id={id} kind={kind} /> : null;
}

function Editor({ id, kind }: { id: string; kind: GroupKind }) {
  const isCollection = kind === 'collection';
  const sections = contributions('groupSections').filter(({ accepts }) => accepts?.(kind) ?? true);
  const { current, choose } = useOpenSection('group', id, sections);
  if (!current) return null;
  const { component: Current } = current;
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<ItemIcon node={{ id, kind, method: null, color: null }} />}
        label={isCollection ? t('Tên collection') : t('Tên folder')}
        onRename={(name) => editDoc<'folder'>(id, { name })}
      />
      <SectionBar
        id={id}
        row="edit"
        label={isCollection ? t('Các mục của collection') : t('Các mục của folder')}
        sections={sections}
        current={current.id}
        onChange={choose}
        trailing={<Parts of="groupTools" id={id} />}
      />
      <Parts of="editorNotices" id={id} />
      <div className={styles.content}>
        <Safe place={`group:${current.id}`}>
          <Current key={current.id} id={id} />
        </Safe>
      </div>
    </div>
  );
}
