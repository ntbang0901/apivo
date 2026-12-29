import type { ScanPlace, ScanStatus, ScanValue } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { announce, type Done, type MoveTarget, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import { openWorkspace, useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { withVault } from '@/state/vault';
import { openDialog } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { showSpot } from '../actions';
import { isMockCode } from '../describe';
import { ReasonDialog, VaultDialog, type VaultTarget } from '../dialogs';
import { isInPreset, openPresetWith } from '../presets';
import { placesOf, readReport, useScanPage } from './state';

const currentWorkspace = () => useSession.getState().workspace?.id;

async function placesOfAll(values: ScanValue[]): Promise<ScanPlace[]> {
  const found = await Promise.all(values.map(({ key }) => placesOf(key)));
  return found.flat().filter(({ ignored }) => !ignored);
}

/** Each workspace is stored separately, since secret variables belong to a workspace. */
async function moveAll(places: ScanPlace[], target: MoveTarget) {
  const groups = Map.groupBy(places, ({ workspace }) => workspace);
  const done: Done[] = [];
  const failed: string[] = [];
  const stale: string[] = [];
  for (const [workspace, list] of groups) {
    const [first] = list;
    if (!first) continue;
    const root = workspace === currentWorkspace() ? undefined : first.root;
    try {
      done.push({ root, moved: await move(list, target, root) });
    } catch (error) {
      failed.push(`${first.workspaceName}: ${errorMessage(error)}`);
      stale.push(first.root);
    }
  }
  // Usually the file changed since the scan, so show the places that are right now.
  if (stale.length) await call('scan.run', { job: crypto.randomUUID(), roots: stale });
  return { done, failed };
}

async function keep(values: ScanValue[], target: MoveTarget): Promise<void> {
  if (useScanPage.getState().isKeeping) return;
  useScanPage.setState({ isKeeping: true });
  await attempt(t("Couldn't store it"), async () => {
    const places = await placesOfAll(values);
    // The app cannot edit mock code, header presets, hand-written comments or broken files, only point at
    // them.
    const readable = places.filter((place) => place.pointer !== '' && !isMockCode(place));
    const work = () => moveAll(readable, target);
    const result = await (target.kind === 'vault' ? withVault(work) : work());
    // Closing the vault unlock dialog means giving up.
    if (!result) return;
    const { done, failed } = result;
    if (done.length) announce(done);
    if (failed.length) toastError(t("Couldn't store it"), failed.join('\n'));
    // Header presets still holding values were already mentioned in the stored message.
    const told = new Set(done.flatMap(({ moved }) => moved.left.map(({ item }) => item)));
    const broken = places.filter(
      (place) => !readable.includes(place) && !told.has(place.item),
    ).length;
    if (broken) {
      toast(
        t(
          '{count} {count:place is|places are} in mock code, header presets, comments or broken files, edit by hand',
          {
            count: broken,
          },
        ),
        {
          kind: 'warn',
        },
      );
    }
  });
  await readReport();
  useScanPage.setState({ isKeeping: false });
}

export const keepValues = (values: ScanValue[]): Promise<void> =>
  keep(values, { kind: 'variable' });

export async function vaultValue(value: ScanValue): Promise<void> {
  const places = await attempt(t("Couldn't store it"), () => placesOfAll([value]));
  const [first] = places ?? [];
  if (!first) return;
  const suggested = { label: value.label, rule: value.rule, field: first.field };
  const target = await openDialog<VaultTarget>((close) => (
    <VaultDialog finding={suggested} host="" close={close} />
  ));
  if (target) await keep([value], target);
}

export async function markValues(values: ScanValue[], status: ScanStatus): Promise<void> {
  let reason = '';
  if (status === 'ignored') {
    const typed = await openDialog<string>((close) => (
      <ReasonDialog isGone={values.every(({ places }) => !places)} close={close} />
    ));
    if (typed === undefined) return;
    reason = typed;
  }
  await attempt(t("Couldn't mark it"), () =>
    call('scan.mark', { keys: values.map(({ key }) => key), status, reason }),
  );
  await readReport();
}

export async function openFound(place: ScanPlace): Promise<void> {
  if (place.workspace !== currentWorkspace() && !(await openWorkspace(place.root))) return;
  if (isInPreset(place)) await openPresetWith(place.field, place.name);
  else if (place.pointer) await showSpot(place);
  else openItem(place.item);
}
