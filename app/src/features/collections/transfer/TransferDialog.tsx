import { Copy as CopyIcon, FolderInput } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { Needs, Places, TreeNode } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { describeItems, moveItems } from '@/features/parts/items';
import { t } from '@/i18n';
import { PlacePicker, TO_BE_MADE } from '@/shell/PlacePicker';
import { useSession } from '@/state/session';
import { nodeOf, outermost } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Spinner } from '@/ui/Spinner';
import { Field } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { copyInto } from '../actions';
import { revealItem } from '../view';
import { Environments, missingEnvironments } from './Environments';
import { savedForTransfer, transfer } from './run';
import styles from './transfer.module.css';

export async function moveTo(ids: string[]): Promise<void> {
  const items = outermost(ids);
  if (!items.length) return;
  // Cửa sổ khác có thể vừa tạo thêm workspace.
  const recent = await call('workspace.recent').catch(() => null);
  if (recent) useSession.setState({ recent });
  await openDialog((close) => <TransferDialog ids={items} close={close} />);
}

/** Collection và môi trường đứng ở cấp ngoài cùng, nên chỉ cần chọn workspace. */
const standsAlone = (node: TreeNode | undefined) =>
  node?.kind !== 'request' && node?.kind !== 'folder';

/** Những gì cần biết về workspace nhận trước khi chuyển sang đó. */
interface Survey {
  places: Places;
  needs: Needs;
}

function useSurvey(ids: string[], path: string | null) {
  const [survey, setSurvey] = useState<Survey | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    setSurvey(null);
    setProblem(null);
    if (!path) return;
    let isStale = false;
    Promise.all([call('item.places', { path }), call('item.needs', { ids, to: path })])
      .then(([places, needs]) => !isStale && setSurvey({ places, needs }))
      .catch((error) => !isStale && setProblem(errorMessage(error)));
    return () => {
      isStale = true;
    };
  }, [ids, path]);
  return { survey, problem };
}

function titleFor(isMove: boolean, name: string, count: number): string {
  if (count > 1)
    return isMove ? t('Chuyển {count} mục', { count }) : t('Chép {count} mục', { count });
  return isMove ? t('Chuyển “{name}”', { name }) : t('Chép “{name}”', { name });
}

function TransferDialog({ ids, close }: { ids: string[]; close: () => void }) {
  const { workspace, recent } = useSession();
  const isRoot = standsAlone(nodeOf(ids[0]));
  const others = recent.filter(({ id }) => id !== workspace?.id);
  const [path, setPath] = useState((isRoot ? others[0]?.path : workspace?.path) ?? null);
  const [isMove, setMove] = useState(true);
  const [parent, setParent] = useState<string | null>(null);
  const [made, setMade] = useState<string | null>(null);
  const [skipped, setSkipped] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const isHere = path === workspace?.path;
  const { survey, problem } = useSurvey(ids, isHere ? null : path);
  const { name, count } = describeItems(ids);

  const missing = survey ? missingEnvironments(survey.needs).map(({ id }) => id) : [];
  const environments = missing.filter((id) => !skipped.includes(id));
  const target = others.find((one) => one.path === path)?.name ?? '';

  const run = async (): Promise<boolean> => {
    if (isHere) {
      const place = { parent: parent ?? '' };
      if (!isMove) await copyInto(ids, place);
      else if (await moveItems(ids, place)) revealItem(ids[0] ?? '');
      return true;
    }
    if (!path || !(await savedForTransfer(ids))) return false;
    const place = !isRoot && parent && parent !== TO_BE_MADE ? { parent } : {};
    const created = parent === TO_BE_MADE && made ? { newCollection: made } : {};
    const move = { ids, to: path, place, environments, isMove, ...created };
    return (await transfer(move, target)) !== null;
  };
  const submit = async () => {
    setBusy(true);
    const isDone = await run();
    setBusy(false);
    if (isDone) close();
  };

  return (
    <Dialog
      title={titleFor(isMove, name, count)}
      size="md"
      submitLabel={isMove ? t('Chuyển') : t('Chép')}
      submitDisabled={!path || (!isHere && !survey) || (!isRoot && !parent)}
      busy={busy}
      extra={
        <Segmented
          label={t('Cách làm')}
          size="md"
          value={isMove ? 'move' : 'copy'}
          options={[
            { value: 'move', label: t('Chuyển'), icon: FolderInput },
            { value: 'copy', label: t('Chép'), icon: CopyIcon },
          ]}
          onChange={(way) => setMove(way === 'move')}
        />
      }
      onClose={close}
      onSubmit={() => void submit()}
    >
      {isRoot && !others.length ? (
        <Banner>
          {t('Chưa có workspace nào khác. Tạo hoặc mở thêm một workspace rồi quay lại đây.')}
        </Banner>
      ) : (
        <Field id="transfer-workspace" label={t('Workspace')}>
          <Select
            id="transfer-workspace"
            label={t('Workspace')}
            value={path}
            options={[
              ...(isRoot || !workspace
                ? []
                : [
                    {
                      value: workspace.path,
                      label: t('{name} (đang mở)', { name: workspace.name }),
                    },
                  ]),
              ...others.map((one) => ({ value: one.path, label: one.name, description: one.path })),
            ]}
            onChange={(next) => {
              setPath(next);
              setParent(null);
              setMade(null);
            }}
          />
        </Field>
      )}
      {problem && <Banner kind="error">{problem}</Banner>}
      {!isRoot && isHere && (
        <PlacePicker
          label={t('Đặt vào')}
          value={parent}
          onChange={setParent}
          without={isMove ? ids : []}
        />
      )}
      {!isHere && !survey && !problem && path && !isRoot && (
        <div className={styles.waiting}>
          <Spinner />
        </div>
      )}
      {!isHere && survey && (
        <>
          {!isRoot && (
            <PlacePicker
              label={t('Đặt vào')}
              value={parent}
              onChange={setParent}
              elsewhere={{ places: survey.places, made, onMake: setMade }}
            />
          )}
          <Environments
            needs={survey.needs}
            chosen={environments}
            onChange={(ids) => setSkipped(missing.filter((id) => !ids.includes(id)))}
          />
        </>
      )}
    </Dialog>
  );
}
