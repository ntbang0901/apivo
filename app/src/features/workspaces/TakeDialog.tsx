import { FolderOpen, Folders } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { TreeView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { useOtherWorkspaces } from '@/features/parts/otherWorkspaces';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Skeleton } from '@/ui/Skeleton';
import { Inside } from './Inside';
import styles from './TakeDialog.module.css';
import { nodesIn, type Source, take } from './taking';

/** Chọn workspace, xem bên trong có gì, rồi chép collection hoặc môi trường sang workspace đang mở. */
export function TakeDialog({ close }: { close: () => void }) {
  const sources: Source[] = useOtherWorkspaces();
  const [other, setOther] = useState<Source | null>(null);
  const [path, setPath] = useState(sources[0]?.path ?? '');
  const all = other ? [...sources, other] : sources;
  const source = all.find((one) => one.path === path);
  const { tree, problem } = useInside(path);
  const [chosen, setChosen] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const choose = (next: string) => {
    setPath(next);
    setChosen([]);
    setFailure(null);
  };
  const pick = async () => {
    const picked = await platform.pickFolder({ title: t("Choose the workspace's folder") });
    if (!picked) return;
    if (!sources.some((one) => one.path === picked)) {
      setOther({ name: lastPart(picked), path: picked });
    }
    choose(picked);
  };
  const submit = async () => {
    if (!source || !tree) return;
    setBusy(true);
    try {
      await take(source, nodesIn(tree, chosen));
      close();
    } catch (error) {
      setFailure(errorMessage(error));
      setBusy(false);
    }
  };
  const toggle = (id: string, on: boolean) =>
    setChosen((old) => (on ? [...old, id] : old.filter((one) => one !== id)));

  return (
    <Dialog
      title={t('Add from another workspace')}
      description={t(
        'Copies are separate from the originals. Secret values are not copied and must be entered again here.',
      )}
      size="md"
      submitLabel={
        chosen.length > 0 ? t('Add {count} {count:item|items}', { count: chosen.length }) : t('Add')
      }
      submitDisabled={chosen.length === 0}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <div className={styles.source}>
        {all.length > 0 && (
          <Select
            label={t('Take from workspace')}
            className={styles.select ?? ''}
            value={path}
            options={all.map(({ name, path }) => ({
              value: path,
              label: name,
              description: path,
            }))}
            onChange={choose}
          />
        )}
        <Button icon={FolderOpen} onClick={() => void pick()}>
          {t('Another folder…')}
        </Button>
      </div>
      {failure && <Banner kind="error">{failure}</Banner>}
      <div className={styles.inside}>
        {!path && (
          <EmptyState icon={Folders} title={t('No other workspace yet')}>
            {t('Choose the folder of a workspace on this machine to take things from it.')}
          </EmptyState>
        )}
        {problem && <Banner kind="error">{problem}</Banner>}
        {path && !tree && !problem && <Skeleton />}
        {tree && <Inside tree={tree} chosen={chosen} onToggle={toggle} />}
      </div>
    </Dialog>
  );
}

function useInside(path: string) {
  const [found, setFound] = useState<{
    path: string;
    tree: TreeView | null;
    problem: string | null;
  }>({ path: '', tree: null, problem: null });
  useEffect(() => {
    if (!path) return;
    let stale = false;
    call('workspace.peek', { path })
      .then((tree) => !stale && setFound({ path, tree, problem: null }))
      .catch((error) => !stale && setFound({ path, tree: null, problem: errorMessage(error) }));
    return () => {
      stale = true;
    };
  }, [path]);
  return found.path === path ? found : { tree: null, problem: null };
}
