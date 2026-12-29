import type { ReactNode } from 'react';
import type { Kind } from '@/engine/api';
import { t } from '@/i18n';
import { kindTitle } from '@/shell/kinds';
import { Parts } from '@/shell/Parts';
import { runCommand, sectionsFor } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { useDocs } from '@/state/docs';
import { Button } from '@/ui/Button';
import { SectionBar, useOpenSection } from '../sections';
import styles from './ItemSections.module.css';

interface Props {
  id: string;
  under?: ((section: string) => ReactNode) | undefined;
}

/** The sections to fill in: Params, Authorization, Headers… each contributed by a feature. */
export function ItemSections({ id, under }: Props) {
  const kind = useDocs(({ docs }) => docs[id]?.doc.kind);
  // Each section calls its own hook, so a change of item kind has to rebuild.
  return kind ? <Sections key={kind} id={id} kind={kind} under={under} /> : null;
}

function Sections({ id, kind, under }: Props & { kind: Kind }) {
  const sections = sectionsFor('requestSections', kind);
  const { current, choose } = useOpenSection(kind, id, sections);
  if (!current) return null;
  const { component: Current } = current;
  return (
    <div className={styles.sections}>
      <SectionBar
        id={id}
        row="edit"
        label={
          kind === 'request'
            ? t('Request sections')
            : t('{name} sections', { name: kindTitle(kind) })
        }
        sections={sections}
        current={current.id}
        onChange={choose}
        trailing={
          kind === 'request' && (
            <Button size="sm" variant="ghost" onClick={() => runCommand('cookies.open')}>
              Cookies
            </Button>
          )
        }
      />
      {under?.(current.id)}
      <Parts of="editorNotices" id={id} />
      <div className={styles.content}>
        <Safe place={`${kind}:${current.id}`}>
          <Current key={current.id} id={id} />
        </Safe>
      </div>
    </div>
  );
}
