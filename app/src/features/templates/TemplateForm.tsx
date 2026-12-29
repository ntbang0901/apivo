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
  /** What the user typed. Elsewhere the template's preset values are used. */
  values: Record<string, string>;
  onValues: (values: Record<string, string>) => void;
}

/** The places the template needs filled, and everything the created collection will have. */
export function TemplateForm({ view, name, onName, values, onValues }: Props) {
  const branches = useMemo(() => flatten(view.tree), [view.tree]);
  return (
    <>
      <div className={styles.fields}>
        {view.about && <p className={styles.about}>{view.about}</p>}
        <TextField label={t('Collection name')} value={name} onChange={onName} selectOnFocus />
        {view.ask.map((blank) => (
          <TextField
            key={blank.name}
            label={blank.label || blank.name}
            hint={blank.secret && t("Kept in this machine's encrypted store, never in a file.")}
            type={blank.secret ? 'password' : 'text'}
            value={values[blank.name] ?? blank.value}
            onChange={(value) => onValues({ ...values, [blank.name]: value })}
          />
        ))}
      </div>
      <section aria-label={t('Preview')} className={styles.preview}>
        <ContentPreview
          nodes={branches}
          read={async (id) => {
            const branch = branches.find((one) => one.id === id);
            if (!branch) throw new Error(t('This template just changed. Pick it again.'));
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
