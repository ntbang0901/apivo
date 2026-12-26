import { FolderOpen, Folders } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { TreeView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { inUse, lastPart, useKnown } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Spinner } from '@/ui/Spinner';
import { Inside } from './Inside';
import styles from './TakeDialog.module.css';
import { nodesIn, type Source, take } from './taking';

/** Chọn workspace, xem bên trong có gì, rồi chép collection hoặc môi trường sang workspace đang mở. */
export function TakeDialog({ close }: { close: () => void }) {
  const sources = useSources();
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
    const picked = await platform.pickFolder({ title: t('Chọn thư mục của workspace') });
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
      title={t('Thêm từ workspace khác')}
      description={t(
        'Bản chép tách riêng với bản gốc. Giá trị bí mật và giá trị riêng của máy không đi theo.',
      )}
      size="md"
      submitLabel={chosen.length > 0 ? t('Thêm {count} mục', { count: chosen.length }) : t('Thêm')}
      submitDisabled={chosen.length === 0}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <div className={styles.source}>
        {all.length > 0 && (
          <Select
            label={t('Lấy từ workspace')}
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
          {t('Thư mục khác…')}
        </Button>
      </div>
      {failure && <Banner kind="error">{failure}</Banner>}
      <div className={styles.inside}>
        {!path && (
          <EmptyState icon={Folders} title={t('Chưa có workspace nào khác')}>
            {t('Chọn thư mục của một workspace trên máy này để lấy đồ từ đó.')}
          </EmptyState>
        )}
        {problem && <Banner kind="error">{problem}</Banner>}
        {path && !tree && !problem && (
          <div className={styles.waiting}>
            <Spinner />
          </div>
        )}
        {tree && <Inside tree={tree} chosen={chosen} onToggle={toggle} />}
      </div>
    </Dialog>
  );
}

/** Những workspace khác đang có mặt trên máy. */
function useSources(): Source[] {
  const current = useSession((state) => state.workspace?.id);
  const list = useKnown((state) => state.list);
  return inUse(list).filter(({ id, presence }) => id !== current && presence !== 'missing');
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
