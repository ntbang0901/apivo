import { useEffect, useState } from 'react';
import type { FolderInfo } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { adoptScratch, describeScratch, loadScratch, useScratch } from '@/state/scratch';
import { abandonOpening, createWorkspace, openWorkspace } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { CloneProgress, cloneInto, useClone } from './cloning';
import { runCommand } from './registry';
import { type Source, Sources } from './Sources';

/** `git@host:team/repo.git` becomes `repo`. */
const repoName = (url: string) =>
  url
    .trim()
    .replace(/[\\/]+$/, '')
    .split(/[\\/:]/)
    .at(-1)
    ?.replace(/\.git$/, '') ?? '';

interface Props {
  initial: Source;
  importWith?: string;
  close: () => void;
}

export function CreateWorkspace({ initial, importWith = 'import.migrate', close }: Props) {
  const [source, choose] = useState(initial);
  const [name, setName] = useState('');
  const [url, setUrl] = useState('');
  const [chosen, setChosen] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const clone = useClone();
  const isGit = source === 'git';
  const title = isGit ? repoName(url) : name.trim();
  const suggested = useSuggestion(title);
  const path = chosen ?? suggested;
  const folder = useFolder(path);
  const opens = !isGit && folder?.isWorkspace === true;
  const scratch = useScratchContents();
  const [takes, setTakes] = useState(true);
  // A template makes a brand new workspace, while a Git clone already has its content.
  const offers = (source === 'empty' || source === 'import') && !opens && scratch?.something;
  const isPlaced = chosen === null || chosen.trim() !== '';
  /** The previous error no longer applies once the user changed something. */
  const afresh =
    <T,>(set: (value: T) => void) =>
    (value: T) => {
      setProblem(null);
      set(value);
    };
  const setSource = afresh(choose);

  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      // Typing a name and pressing Enter at once, the shown suggestion is still for the earlier text.
      const target = chosen ?? (await suggest(title));
      let isOpen = true;
      if (isGit) await cloneInto(url.trim(), target, clone.begin());
      else if (opens) isOpen = await openWorkspace(target);
      else if (offers && takes) isOpen = await adoptScratch(target, title);
      // `false` means the user gave up midway and the dialog is closed.
      else if (!(await createWorkspace(target, title, templateOf(source)))) return;
      close();
      if (isOpen && source === 'import') runCommand(importWith);
    } catch (error) {
      if (!clone.isStopped()) setProblem(errorMessage(error));
      setBusy(false);
      clone.end();
    }
  };
  const pick = async () => {
    const picked = await platform.pickFolder({ title: t('Choose a folder') });
    if (picked) afresh(setChosen)(picked);
  };
  const leave = () => {
    // Closing the dialog while cloning stops it, rather than letting it run unseen.
    clone.stop();
    // A drive may never answer; without abandoning, every later open waits for it. While moving from the
    // scratch area it is not abandoned, so data does not end up split in two places.
    if (busy && !(offers && takes)) abandonOpening();
    close();
  };

  return (
    <Dialog
      title={t('Create workspace')}
      description={t('A workspace is a folder of readable files that you can keep in Git.')}
      size="md"
      submitLabel={submitLabel(isGit, opens)}
      submitDisabled={!isPlaced || (!opens && !title)}
      busy={busy}
      onClose={leave}
      onSubmit={() => void submit()}
    >
      <Sources value={source} disabled={busy} onChange={setSource} />
      {isGit ? (
        <TextField
          key="url"
          label={t('Git repository URL')}
          value={url}
          onChange={afresh(setUrl)}
          mono
          disabled={busy}
          placeholder="https://github.com/team/repo.git"
          data-first-focus
        />
      ) : (
        <TextField
          key="name"
          label={t('Name')}
          value={name}
          onChange={afresh(setName)}
          disabled={busy}
          placeholder={t('For example: Payments project')}
          data-first-focus
        />
      )}
      <TextField
        label={t('Folder')}
        value={path}
        onChange={afresh(setChosen)}
        mono
        disabled={busy}
        error={isGit ? null : problem}
        hint={hintFor(folder, isGit)}
        action={
          <Button disabled={busy} onClick={() => void pick()}>
            {t('Choose…')}
          </Button>
        }
      />
      {offers && (
        <Checkbox
          label={t('Bring the scratch space along: {what}', { what: describeScratch(scratch) })}
          checked={takes}
          disabled={busy}
          onChange={setTakes}
        />
      )}
      {isGit && problem && <Banner kind="error">{problem}</Banner>}
      {clone.job && <CloneProgress job={clone.job} onStop={clone.stop} />}
    </Dialog>
  );
}

/** Asked once when the dialog opens, to know whether the scratch area has anything worth taking. */
function useScratchContents() {
  useEffect(() => void loadScratch().catch(() => {}), []);
  return useScratch((state) => state.contents);
}

/** An empty workspace and one about to receive another app's data have no template. */
const templateOf = (source: Source) =>
  source === 'project' || source === 'testing' || source === 'playground' ? source : undefined;

function submitLabel(isGit: boolean, opens: boolean): string {
  if (isGit) return t('Clone');
  return opens ? t('Open') : t('Create');
}

/** A still-empty folder in `~/s1post`, named after the name. */
const suggest = (name: string) => call('workspace.suggest', { name: name || 'workspace' });

function useSuggestion(name: string): string {
  const [path, setPath] = useState('');
  useEffect(() => {
    let stale = false;
    suggest(name)
      .then((next) => !stale && setPath(next))
      .catch(() => {});
    return () => {
      stale = true;
    };
  }, [name]);
  return path;
}

function useFolder(path: string): FolderInfo | null {
  const [folder, setFolder] = useState<FolderInfo | null>(null);
  useEffect(() => {
    let stale = false;
    if (!path) return;
    call('workspace.inspect', { path })
      .then((info) => !stale && setFolder(info))
      // A half-typed path says nothing yet.
      .catch(() => !stale && setFolder(null));
    return () => {
      stale = true;
    };
  }, [path]);
  return folder;
}

function hintFor(folder: FolderInfo | null, isGit: boolean): string {
  if (isGit) return t('This folder must be empty or not exist yet.');
  if (folder?.isWorkspace)
    return t('This folder is already a workspace. Select Open to keep using it.');
  if (folder?.inside) {
    return t('This folder is inside the workspace {name}. The two workspaces stay separate.', {
      name: lastPart(folder.inside),
    });
  }
  if (folder?.hasFiles)
    return t(
      'This folder has other files. The app only adds its own files and leaves the rest alone.',
    );
  return t("The folder will be created if it doesn't exist.");
}
