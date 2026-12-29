import { Eye, Pencil } from 'lucide-react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealBefore } from '@/editor/place';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useHeld, useHeldScroll } from '@/state/held';
import { Button } from '@/ui/Button';
import { Markdown } from '@/ui/Markdown';
import { EmptyState } from '@/ui/Notice';
import styles from './DocsEditor.module.css';
import { TagsField } from './TagsField';

interface Props {
  id: string;
  description: string;
  onDescription: (description: string) => void;
  /** Missing when the label is placed elsewhere. */
  tags?: string[];
  onTags?: (tags: string[]) => void;
  variables: VisibleVariable[];
}

const PLACE = '/description';

/** Documentation in Markdown. Read first; the editor shows only on pressing edit. */
export function DocsEditor({ id, description, onDescription, tags, onTags, variables }: Props) {
  const [editing, setEditing] = useHeld(`docs editing ${id}`, false);
  useRevealBefore(PLACE, !editing, () => setEditing(true));
  const scroll = useHeldScroll(`docs ${id}`);
  const hasText = editing || description !== '';
  return (
    <div className={styles.editor}>
      {(onTags || hasText) && (
        <div className={styles.bar}>
          {tags && onTags && <TagsField tags={tags} onChange={onTags} />}
          {hasText && (
            <Button
              size="sm"
              variant="ghost"
              icon={editing ? Eye : Pencil}
              className={styles.switch}
              onClick={() => setEditing(!editing)}
            >
              {editing ? t('View') : t('Edit')}
            </Button>
          )}
        </div>
      )}
      {editing && (
        <CodeEditor
          label={t('Docs')}
          value={description}
          onChange={onDescription}
          language="markdown"
          variables={variables}
          stateKey={`${id} docs`}
          place={PLACE}
          placeholder={t('Write in Markdown: # heading, **bold**, `code`')}
          className={styles.code}
        />
      )}
      {!editing && description && (
        <div ref={scroll} className={styles.page}>
          <Markdown source={description} />
        </div>
      )}
      {!editing && !description && (
        <EmptyState
          title={t('No docs yet')}
          actions={
            <Button icon={Pencil} onClick={() => setEditing(true)}>
              {t('Write docs')}
            </Button>
          }
        >
          {t('Note what this API is for and what to watch out for.')}
        </EmptyState>
      )}
    </div>
  );
}
