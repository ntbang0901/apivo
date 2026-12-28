import { Copy as CopyIcon, FolderInput } from 'lucide-react';
import { useState } from 'react';
import { call } from '@/engine/client';
import { type Destination, DestinationFields, placeOf } from '@/features/parts/DestinationFields';
import { describeItems, moveItems, standsAlone } from '@/features/parts/items';
import { useOtherWorkspaces } from '@/features/parts/otherWorkspaces';
import { saveFirst } from '@/features/parts/saveFirst';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { nodeOf, outermost } from '@/state/tree';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Segmented } from '@/ui/Toggle';
import { copyInto } from '../actions';
import { revealItem } from '../view';
import { Environments, missingEnvironments } from './Environments';
import { transfer } from './run';

export async function moveTo(ids: string[]): Promise<void> {
  const items = outermost(ids);
  if (!items.length) return;
  await openDialog((close) => <TransferDialog ids={items} close={close} />);
}

function titleFor(isMove: boolean, name: string, count: number): string {
  if (count > 1)
    return isMove
      ? t('Move {count} {count:item|items}', { count })
      : t('Copy {count} {count:item|items}', { count });
  return isMove ? t('Move “{name}”', { name }) : t('Copy “{name}”', { name });
}

function TransferDialog({ ids, close }: { ids: string[]; close: () => void }) {
  const workspace = useSession((state) => state.workspace);
  const others = useOtherWorkspaces();
  const isRoot = standsAlone(nodeOf(ids[0])?.kind);
  const [destination, setDestination] = useState<Destination>({
    path: (isRoot ? others[0]?.path : workspace?.path) ?? null,
    parent: null,
    made: null,
  });
  const { path, parent } = destination;
  const [isMove, setMove] = useState(true);
  const [skipped, setSkipped] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const isHere = path === workspace?.path;
  const { value: survey, problem } = useLoaded(isHere ? null : path, async () => {
    const to = path ?? '';
    const [places, needs] = await Promise.all([
      call('item.places', { path: to }),
      call('item.needs', { ids, to }),
    ]);
    return { places, needs };
  });
  const { name, count } = describeItems(ids);

  const missing = survey ? missingEnvironments(survey.needs).map(({ id }) => id) : [];
  const environments = missing.filter((id) => !skipped.includes(id));
  const target = others.find((one) => one.path === path)?.name ?? '';

  const run = async (): Promise<boolean> => {
    if (isHere) {
      const place = { parent: parent ?? '' };
      if (!isMove) await copyInto(ids, place);
      else if (!(await moveItems(ids, place))) return false;
      else revealItem(ids[0] ?? '');
      return true;
    }
    const why = t('The other workspace only gets what has been saved.');
    if (!path || !(await saveFirst(ids, why))) return false;
    const move = { ids, to: path, place: {}, environments, isMove, ...placeOf(destination) };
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
      submitLabel={isMove ? t('Move') : t('Copy')}
      submitDisabled={!path || (!isHere && !survey) || (!isRoot && !parent)}
      busy={busy}
      extra={
        <Segmented
          label={t('Action')}
          size="md"
          value={isMove ? 'move' : 'copy'}
          options={[
            { value: 'move', label: t('Move'), icon: FolderInput },
            { value: 'copy', label: t('Copy'), icon: CopyIcon },
          ]}
          onChange={(way) => setMove(way === 'move')}
        />
      }
      onClose={close}
      onSubmit={() => void submit()}
    >
      <DestinationFields
        value={destination}
        onChange={setDestination}
        isRoot={isRoot}
        hideHere={isRoot}
        places={survey?.places ?? null}
        problem={problem}
        without={isMove ? ids : []}
      />
      {!isHere && survey && (
        <Environments
          needs={survey.needs}
          chosen={environments}
          onChange={(ids) => setSkipped(missing.filter((id) => !ids.includes(id)))}
        />
      )}
    </Dialog>
  );
}
