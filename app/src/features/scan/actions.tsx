import type { ScanFinding, ScanSpotRef } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { docOf, saveDoc } from '@/state/docs';
import { useSettings } from '@/state/settings';
import { withVault } from '@/state/vault';
import { openDialog } from '@/ui/dialogs';
import { ReasonDialog, VaultDialog, type VaultTarget } from './dialogs';
import { scanList } from './presets';

type Spot = Pick<ScanFinding, 'item' | 'pointer' | 'from' | 'to'>;

const places = (findings: ScanFinding[]): ScanSpotRef[] =>
  findings.map(({ item, pointer, from }) => ({ item, pointer, from }));

export async function keepInVariable(findings: ScanFinding[]): Promise<void> {
  const moved = await attempt(t("Couldn't store it"), () => move(findings, { kind: 'variable' }));
  if (moved) announce([{ moved }]);
}

export async function showSpot({ item, pointer, from, to }: Spot): Promise<void> {
  // A saved body has no field of its own; it has to be extracted in the Body section.
  const isSaved = pointer.startsWith('/savedBodies/');
  await openPlace(item, isSaved ? { pointer: '/body', from: 0, to: 0 } : { pointer, from, to });
}

/** The host in the request's address, to suggest who may receive the value. */
function hostOf(id: string): string {
  const doc = docOf(id)?.doc;
  const url = doc && 'url' in doc ? doc.url : '';
  return /^[a-z][a-z0-9+.-]*:\/\/(?:[^/?#@]*@)?([^/?#{}]+)/i.exec(url)?.[1] ?? '';
}

export async function keepInVault(finding: ScanFinding): Promise<void> {
  const target = await openDialog<VaultTarget>((close) => (
    <VaultDialog finding={finding} host={hostOf(finding.item)} close={close} />
  ));
  if (!target) return;
  const moved = await attempt(t("Couldn't store it"), () =>
    withVault(() => move([finding], target)),
  );
  if (moved) announce([{ moved }]);
}

/** Records into the ignore list, or removes with `undo`. Returns the open versions of those items. */
async function setIgnored(findings: ScanFinding[], how: { reason?: string; undo?: boolean }) {
  const ids = [...new Set(findings.map(({ item }) => item))];
  const opened = ids.map((id) => ({ id, open: docOf(id) }));
  const items = opened.map(({ id, open }) => (open ? { id, doc: open.doc } : { id }));
  await call('scan.ignore', { items, places: places(findings), ...how });
  return opened.flatMap(({ open }) => open ?? []);
}

export async function ignore(findings: ScanFinding[], reason = ''): Promise<void> {
  await attempt(t("Couldn't ignore it"), async () => {
    const opened = await setIgnored(findings, { reason });
    const said = t('Written to {scanList}. This value will not be reported again.', {
      scanList: scanList(),
    });
    undoable(said, () => attempt(t("Couldn't undo"), () => setIgnored(findings, { undo: true })));
    // A version held by blocking can now be saved.
    for (const open of opened) {
      if (open.dirty && open.saved && useSettings.getState().autoSave) await saveDoc(open.id);
    }
  });
}

export async function ignoreWithReason(findings: ScanFinding[]): Promise<void> {
  const reason = await openDialog<string>((close) => <ReasonDialog close={close} />);
  if (reason !== undefined) await ignore(findings, reason);
}
