import { EditorHead } from '@/features/parts/EditorHead';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { contributions, type EditorSection } from '@/shell/registry';
import { editDoc, useDoc } from '@/state/docs';
import { useSection } from '@/state/sections';
import { SectionTabs } from '@/ui/SectionTabs';
import styles from './GroupEditor.module.css';

/** Khung sửa collection và folder. Những gì đặt ở đây được mọi request bên trong dùng chung. */
export function GroupEditor({ id }: { id: string }) {
  const doc = useDoc<'collection' | 'folder'>(id);
  const [wanted, choose] = useSection('group', id, 'overview');
  if (!doc) return null;
  const { kind } = doc;
  const sections = contributions('groupSections').filter(({ accepts }) => accepts?.(kind) ?? true);
  const current = sections.find((section) => section.id === wanted) ?? sections[0];
  if (!current) return null;
  const { component: Current } = current;
  return (
    <div className={styles.editor}>
      <EditorHead
        id={id}
        icon={<ItemIcon node={{ id, kind, method: null, color: null }} />}
        label={kind === 'collection' ? t('Tên collection') : t('Tên folder')}
        onRename={(name) => editDoc<'folder'>(id, { name })}
      />
      <Tabs
        key={kind}
        id={id}
        kind={kind}
        sections={sections}
        current={current.id}
        onChange={choose}
      />
      <div className={styles.content}>
        <Current key={current.id} id={id} />
      </div>
    </div>
  );
}

interface TabsProps {
  id: string;
  kind: 'collection' | 'folder';
  sections: EditorSection[];
  current: string;
  onChange: (section: string) => void;
}

function Tabs({ id, kind, sections, current, onChange }: TabsProps) {
  // Danh sách mục của một loại phần tử là cố định, nên số hook gọi ở đây không đổi.
  const marks = sections.map(({ useMark }) => useMark?.(id));
  return (
    <SectionTabs
      label={kind === 'collection' ? t('Các mục của collection') : t('Các mục của folder')}
      value={current}
      onChange={onChange}
      sections={sections.map((section, index) => {
        const mark = marks[index];
        return {
          id: section.id,
          label: section.title(),
          count: typeof mark === 'boolean' ? undefined : mark,
          marked: mark === true,
        };
      })}
    />
  );
}
