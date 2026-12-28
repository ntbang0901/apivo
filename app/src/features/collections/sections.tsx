import type { SendSettings } from '@/engine/api';
import { AuthEditor } from '@/features/parts/AuthEditor';
import { DocsEditor } from '@/features/parts/DocsEditor';
import { HeadersEditor } from '@/features/parts/HeadersEditor';
import { PinnedEnvironments } from '@/features/parts/PinnedEnvironments';
import { ScriptsEditor } from '@/features/parts/ScriptsEditor';
import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { TagsField } from '@/features/parts/TagsField';
import { VariablesEditor } from '@/features/parts/VariablesEditor';
import { t } from '@/i18n';
import type { EditorSection } from '@/shell/registry';
import { blankSettings } from '@/state/blank';
import { editDoc, useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { inheritedAuth, inheritedHeaders, useLevels, useParent } from '@/state/inherited';
import { everythingIn, isItem, useTree } from '@/state/tree';
import { useVariables } from '@/state/variables';
import { TextField } from '@/ui/TextField';
import styles from './GroupEditor.module.css';
import { ProxySettings } from './ProxySettings';

interface Props {
  id: string;
}

const useGroup = (id: string) => useDoc<'collection' | 'folder'>(id);

function Overview({ id }: Props) {
  const doc = useGroup(id);
  const variables = useVariables(id);
  if (!doc) return null;
  return (
    <div className={styles.overview}>
      <DocsEditor
        id={id}
        description={doc.description}
        onDescription={(description) => editDoc<'folder'>(id, { description })}
        variables={variables}
      />
      <aside className={styles.facts} aria-label={t('Info')}>
        {doc.kind === 'collection' && (
          <TextField
            label={t('Status')}
            placeholder={t('For example: In progress')}
            value={doc.status}
            onChange={(status) => editDoc<'collection'>(id, { status })}
          />
        )}
        <div>
          <h3 className={styles.label}>{t('Tags')}</h3>
          <TagsField
            tags={doc.tags}
            onChange={(tags) => editDoc<'folder'>(id, { tags })}
            className={styles.tags}
          />
        </div>
        {doc.kind === 'collection' && <PinnedEnvironments collection={id} />}
        <div>
          <h3 className={styles.label}>{t('Inside')}</h3>
          <Contents id={id} />
        </div>
      </aside>
    </div>
  );
}

function Contents({ id }: Props) {
  const nodes = useTree((state) => state.nodes);
  const inside = everythingIn(id, nodes).slice(1);
  const requests = inside.filter(({ kind }) => isItem(kind)).length;
  return (
    <p>
      {t('{requests} {requests:request|requests}, {folders} {folders:folder|folders}', {
        requests,
        folders: inside.length - requests,
      })}
    </p>
  );
}

function Auth({ id }: Props) {
  const doc = useGroup(id);
  const variables = useVariables(id);
  const levels = useLevels(id);
  const hasParent = useParent(id) !== null;
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <AuthEditor
        auth={doc.auth}
        onChange={(auth) => editDoc<'folder'>(id, { auth })}
        variables={variables}
        place={id}
        inherited={hasParent ? inheritedAuth(levels) : undefined}
      />
    </div>
  );
}

function Headers({ id }: Props) {
  const doc = useGroup(id);
  const variables = useVariables(id);
  const levels = useLevels(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <HeadersEditor
        rows={doc.headers}
        onChange={(headers) => editDoc<'folder'>(id, { headers })}
        variables={variables}
        inherited={inheritedHeaders(levels, doc.headers)}
      />
    </div>
  );
}

function Variables({ id }: Props) {
  const doc = useDoc<'collection'>(id);
  const variables = useVariables(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <VariablesEditor
        scope={id}
        rows={doc.variables}
        onChange={(rows) => editDoc<'collection'>(id, { variables: rows })}
        variables={variables}
      />
    </div>
  );
}

function Scripts({ id }: Props) {
  const doc = useGroup(id);
  if (!doc) return null;
  return (
    <ScriptsEditor
      forGroup
      id={id}
      scripts={doc.scripts}
      onChange={(scripts) => editDoc<'folder'>(id, { scripts })}
    />
  );
}

function Settings({ id }: Props) {
  const doc = useGroup(id);
  const levels = useLevels(id);
  const variables = useVariables(id);
  if (!doc) return null;
  const change = (settings: SendSettings) => editDoc<'folder'>(id, { settings });
  return (
    <div className={styles.page}>
      <SettingsEditor settings={doc.settings} onChange={change} levels={levels}>
        <ProxySettings
          id={id}
          settings={doc.settings}
          levels={levels}
          variables={variables}
          onChange={change}
        />
      </SettingsEditor>
    </div>
  );
}

export const groupSections: EditorSection[] = [
  {
    id: 'overview',
    title: () => t('Overview'),
    order: 10,
    component: Overview,
    holds: ['description', 'tags'],
    useMark: (id) => Boolean(useGroup(id)?.description),
  },
  {
    id: 'auth',
    title: () => t('Authorization'),
    order: 20,
    component: Auth,
    holds: ['auth'],
    useMark: (id) => (useGroup(id)?.auth ?? null) !== null,
  },
  {
    id: 'variables',
    title: () => t('Variables'),
    order: 30,
    component: Variables,
    holds: ['variables'],
    accepts: (kind) => kind === 'collection',
    useMark: (id) => useDoc<'collection'>(id)?.variables?.length ?? 0,
  },
  {
    id: 'headers',
    title: () => t('Headers'),
    order: 40,
    component: Headers,
    holds: ['headers'],
    useMark: (id) => useGroup(id)?.headers.length ?? 0,
  },
  {
    id: 'scripts',
    title: () => t('Scripts'),
    order: 50,
    component: Scripts,
    holds: ['scripts'],
    useMark: (id) => {
      const scripts = useGroup(id)?.scripts;
      return Boolean(scripts?.beforeRequest.trim() || scripts?.afterResponse.trim());
    },
  },
  {
    id: 'settings',
    title: () => t('Settings'),
    order: 60,
    component: Settings,
    holds: ['settings'],
    useMark: (id) => !equal(useGroup(id)?.settings ?? blankSettings(), blankSettings()),
  },
];
