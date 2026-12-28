import { FieldTable, type RowFlaws } from '@/editor/FieldTable';
import type { Field } from '@/engine/api';
import { AuthEditor } from '@/features/parts/AuthEditor';
import { editCommon, useCommon } from '@/features/parts/common';
import { DocsEditor } from '@/features/parts/DocsEditor';
import { ScriptsEditor } from '@/features/parts/ScriptsEditor';
import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { splitQuery } from '@/features/parts/url';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useHeldScroll } from '@/state/held';
import { inheritedAuth, useLevels, useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { SendsTo } from './SendsTo';
import styles from './sections.module.css';

interface Props {
  id: string;
}

export function ParamsSection({ id }: Props) {
  const doc = useCommon(id);
  const variables = useVariables(useParent(id));
  const scroll = useHeldScroll(`params ${id}`);
  if (!doc) return null;
  const { url, params } = splitQuery(doc);
  return (
    <div ref={scroll} className={styles.page}>
      <FieldTable
        label={t('Params')}
        title={t('Query Params')}
        place="/params"
        rows={params}
        onChange={(params) => editCommon(id, { url, params })}
        variables={variables}
      />
      {doc.pathParams.length > 0 && (
        <FieldTable
          fixed
          flawsOf={unfilled}
          label={t('Biến trong đường dẫn')}
          place="/pathParams"
          rows={doc.pathParams}
          onChange={(pathParams) => editCommon(id, { pathParams })}
          variables={variables}
        />
      )}
      <SendsTo id={id} />
    </div>
  );
}

/** Đoạn chưa có giá trị thì engine gửi nguyên `:tên`, nên phải nhắc trước khi người dùng gửi. */
const unfilled = ({ name, value }: Field): RowFlaws => ({
  name: null,
  value: null,
  missing: value ? undefined : t('Chưa có giá trị, :{name} sẽ được gửi nguyên chữ', { name }),
});

export function AuthSection({ id }: Props) {
  const doc = useCommon(id);
  const parent = useParent(id);
  const variables = useVariables(parent);
  const levels = useLevels(id);
  const scroll = useHeldScroll(`auth ${id}`);
  if (!doc) return null;
  return (
    <div ref={scroll} className={styles.page}>
      <AuthEditor
        auth={doc.auth}
        onChange={(auth) => editCommon(id, { auth })}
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
  const scroll = useHeldScroll(`settings ${id}`);
  if (!doc) return null;
  return (
    <div ref={scroll} className={styles.page}>
      <SettingsEditor
        settings={doc.settings}
        onChange={(settings) => editDoc<'request'>(id, { settings })}
        levels={levels}
      />
    </div>
  );
}

export function DocsSection({ id }: Props) {
  const doc = useCommon(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  return (
    <DocsEditor
      id={id}
      description={doc.description}
      onDescription={(description) => editCommon(id, { description })}
      tags={doc.tags}
      onTags={(tags) => editCommon(id, { tags })}
      variables={variables}
    />
  );
}
