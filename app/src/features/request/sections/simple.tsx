import { FieldTable } from '@/editor/FieldTable';
import { AuthEditor } from '@/features/parts/AuthEditor';
import { DocsEditor } from '@/features/parts/DocsEditor';
import { ScriptsEditor } from '@/features/parts/ScriptsEditor';
import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { inheritedAuth, useLevels, useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import styles from './sections.module.css';

interface Props {
  id: string;
}

export function ParamsSection({ id }: Props) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <FieldTable
        label={t('Params')}
        place="/params"
        rows={doc.params}
        onChange={(params) => editDoc<'request'>(id, { params })}
        variables={variables}
      />
      {doc.pathParams.length > 0 && (
        <FieldTable
          fixed
          label={t('Biến trong đường dẫn')}
          place="/pathParams"
          rows={doc.pathParams}
          onChange={(pathParams) => editDoc<'request'>(id, { pathParams })}
          variables={variables}
        />
      )}
    </div>
  );
}

export function AuthSection({ id }: Props) {
  const doc = useDoc<'request'>(id);
  const parent = useParent(id);
  const variables = useVariables(parent);
  const levels = useLevels(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <AuthEditor
        auth={doc.auth}
        onChange={(auth) => editDoc<'request'>(id, { auth })}
        variables={variables}
        place={parent}
        inherited={parent ? inheritedAuth(levels) : undefined}
      />
    </div>
  );
}

export function ScriptsSection({ id }: Props) {
  const doc = useDoc<'request'>(id);
  if (!doc) return null;
  return (
    <ScriptsEditor
      id={id}
      scripts={doc.scripts}
      onChange={(scripts) => editDoc<'request'>(id, { scripts })}
    />
  );
}

export function SettingsSection({ id }: Props) {
  const doc = useDoc<'request'>(id);
  const levels = useLevels(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <SettingsEditor
        settings={doc.settings}
        onChange={(settings) => editDoc<'request'>(id, { settings })}
        levels={levels}
      />
    </div>
  );
}

export function DocsSection({ id }: Props) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  return (
    <DocsEditor
      id={id}
      description={doc.description}
      onDescription={(description) => editDoc<'request'>(id, { description })}
      tags={doc.tags}
      onTags={(tags) => editDoc<'request'>(id, { tags })}
      variables={variables}
    />
  );
}
