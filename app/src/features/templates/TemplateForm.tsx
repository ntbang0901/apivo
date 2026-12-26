import { useMemo } from 'react';
import type { ItemTree, TemplateView } from '@/engine/api';
import { ContentPreview, type PreviewNode } from '@/features/parts/ContentPreview';
import { t } from '@/i18n';
import { TextField } from '@/ui/TextField';
import styles from './TemplateForm.module.css';

interface Props {
  view: TemplateView;
  name: string;
  onName: (name: string) => void;
  /** Những chỗ người dùng đã gõ. Chỗ khác dùng giá trị có sẵn của mẫu. */
  values: Record<string, string>;
  onValues: (values: Record<string, string>) => void;
}

/** Những chỗ mẫu cần điền, và mọi thứ sẽ có trong collection được tạo. */
export function TemplateForm({ view, name, onName, values, onValues }: Props) {
  const branches = useMemo(() => flatten(view.tree), [view.tree]);
  return (
    <>
      <div className={styles.fields}>
        {view.about && <p className={styles.about}>{view.about}</p>}
        <TextField label={t('Tên collection')} value={name} onChange={onName} selectOnFocus />
        {view.ask.map((blank) => (
          <TextField
            key={blank.name}
            label={blank.label || blank.name}
            hint={blank.secret && t('Cất trong kho mã hóa của máy này, không nằm trong file.')}
            type={blank.secret ? 'password' : 'text'}
            value={values[blank.name] ?? blank.value}
            onChange={(value) => onValues({ ...values, [blank.name]: value })}
          />
        ))}
      </div>
      <section aria-label={t('Xem trước')} className={styles.preview}>
        <ContentPreview
          nodes={branches}
          read={async (id) => {
            const branch = branches.find((one) => one.id === id);
            if (!branch) throw new Error(t('Mẫu này vừa đổi, hãy chọn lại'));
            return branch.doc;
          }}
        />
      </section>
    </>
  );
}

function flatten(
  { id, doc, children }: ItemTree,
  depth = 0,
): (PreviewNode & Pick<ItemTree, 'doc'>)[] {
  const method = doc.kind === 'request' ? doc.method : null;
  const node = { id, kind: doc.kind, name: doc.name, method, color: null, depth, doc };
  return [node, ...children.flatMap((child) => flatten(child, depth + 1))];
}
