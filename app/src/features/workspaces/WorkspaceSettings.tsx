import clsx from 'clsx';
import { Archive, FolderInput, FolderOpen, SlidersHorizontal, Trash2 } from 'lucide-react';
import type { ReactNode } from 'react';
import type { WorkspaceInfo } from '@/engine/api';
import { DocsEditor } from '@/features/parts/DocsEditor';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { PathText } from '@/shell/PathText';
import { ScratchOnly } from '@/shell/Scratch';
import { setArchived, startMoving, startRemoving } from '@/shell/workspaceActions';
import { changeWorkspace, useSession } from '@/state/session';
import { useTree } from '@/state/tree';
import { useVariables } from '@/state/variables';
import { useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import { FileName } from './FileName';
import { LookPicker } from './LookPicker';
import { useTyped } from './useTyped';
import styles from './WorkspaceSettings.module.css';

/** The open workspace's tab. */
export function WorkspaceSettings() {
  const workspace = useSession((state) => state.workspace);
  if (!workspace) return null;
  return (
    <div className={styles.page}>
      <div className={styles.column}>
        <header>
          <h2 className={styles.title}>{t('Workspace settings')}</h2>
          <p className={styles.about}>
            {t('Changes are saved to {manifest} right away, unless noted otherwise.', {
              manifest: workspace.manifest,
            })}
          </p>
        </header>
        {workspace.scratch ? <ScratchOnly /> : <Name workspace={workspace} />}
        {!workspace.scratch && <Folder workspace={workspace} />}
        {!workspace.scratch && <FileName workspace={workspace} />}
        <DefaultEnvironment workspace={workspace} />
        <Part title={t('Own color')}>
          <LookPicker workspace={workspace} />
        </Part>
        <Part title={t('Description')}>
          <Description workspace={workspace} />
        </Part>
        {!workspace.scratch && <Leaving workspace={workspace} />}
      </div>
    </div>
  );
}

export function WorkspaceSettingsLabel() {
  return (
    <>
      <SlidersHorizontal size={14} aria-hidden />
      <span>{t('Workspace settings')}</span>
    </>
  );
}

interface Props {
  workspace: WorkspaceInfo;
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.part}>
      <h3 className={styles.heading}>{title}</h3>
      {children}
    </section>
  );
}

function Name({ workspace: { id, name } }: Props) {
  const [text, setText] = useTyped({
    key: `workspace name ${id}`,
    saved: name,
    problem: t("Couldn't rename it"),
    isValid: (text) => text.trim() !== '',
    save: async (text) => (await changeWorkspace({ id, name: text })).name,
  });
  return (
    <TextField
      label={t('Name')}
      value={text}
      onChange={setText}
      error={text.trim() ? null : t('A workspace needs a name.')}
    />
  );
}

function Folder({ workspace }: Props) {
  return (
    <Part title={t('Folder')}>
      <div className={styles.buttons}>
        <PathText path={workspace.path} className={clsx(styles.path, 'selectable')} />
        <div className={styles.buttons}>
          <Button icon={FolderOpen} onClick={() => void platform.reveal(workspace.path)}>
            {t('Show in folder')}
          </Button>
          <Button icon={FolderInput} onClick={() => void startMoving(workspace)}>
            {t('Move…')}
          </Button>
        </div>
      </div>
    </Part>
  );
}

function DefaultEnvironment({ workspace: { id, environment } }: Props) {
  const { environments, nodes } = useTree();
  const isGone = environment !== null && !environments.includes(environment);
  const choose = (next: string) =>
    void changeWorkspace({ id, environment: next }).catch((error) =>
      toastError(t("Couldn't make the change"), error),
    );
  return (
    <Part title={t('Default environment')}>
      <Select
        label={t('Default environment')}
        className={styles.select ?? ''}
        value={environment ?? ''}
        options={[
          { value: '', label: t('None') },
          ...environments.map((id) => ({ value: id, label: nodes[id]?.name ?? id })),
          ...(isGone ? [{ value: environment, label: t('Deleted environment') }] : []),
        ]}
        onChange={choose}
      />
      <p className={styles.hint}>
        {t(
          'Preselected when someone opens this workspace for the first time. The one you are using now stays.',
        )}
      </p>
    </Part>
  );
}

function Description({ workspace: { id, description } }: Props) {
  const variables = useVariables(null);
  const [text, setText] = useTyped({
    key: `workspace description ${id}`,
    saved: description,
    problem: t("Couldn't save the description"),
    save: async (text) => (await changeWorkspace({ id, description: text })).description,
  });
  return (
    <div className={styles.docs}>
      <DocsEditor
        id={`workspace ${id}`}
        description={text}
        onDescription={setText}
        variables={variables}
      />
    </div>
  );
}

function Leaving({ workspace }: Props) {
  const archived = useKnown(({ list }) => list.find(({ id }) => id === workspace.id)?.archivedAt);
  return (
    <Part title={t('Done with it?')}>
      <div className={styles.buttons}>
        <Button icon={Archive} onClick={() => void setArchived(workspace, !archived)}>
          {archived ? t('Unarchive') : t('Archive')}
        </Button>
        <Button icon={Trash2} variant="danger" onClick={() => void startRemoving(workspace)}>
          {t('Delete workspace…')}
        </Button>
      </div>
      <p className={styles.hint}>
        {archived
          ? t('This workspace is archived, so the lists do not show it.')
          : t(
              'Archiving only hides the workspace from the lists. Files stay and you can bring it back.',
            )}
      </p>
    </Part>
  );
}
