import type { ScanFinding, ScanSpotRef } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import { docOf, saveDoc } from '@/state/docs';
import { useSettings } from '@/state/settings';
import { withVault } from '@/state/vault';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { ReasonDialog, VaultDialog, type VaultTarget } from './dialogs';

const places = (findings: ScanFinding[]): ScanSpotRef[] =>
  findings.map(({ item, pointer, from }) => ({ item, pointer, from }));

export async function keepInVariable(findings: ScanFinding[]): Promise<void> {
  const moved = await attempt(t('Chưa cất được'), () => move(findings, { kind: 'variable' }));
  if (moved) announce([{ moved }]);
}

/** Tên máy trong địa chỉ của request, để gợi ý nơi được nhận giá trị. */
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
  const moved = await attempt(t('Chưa cất được'), () => withVault(() => move([finding], target)));
  if (moved) announce([{ moved }]);
}

export async function ignore(findings: ScanFinding[], reason = ''): Promise<void> {
  await attempt(t('Chưa bỏ qua được'), async () => {
    const opened = [...new Set(findings.map(({ item }) => item))].map((id) => ({
      id,
      open: docOf(id),
    }));
    const items = opened.map(({ id, open }) => (open ? { id, doc: open.doc } : { id }));
    await call('scan.ignore', { items, places: places(findings), reason });
    toast(t('Đã ghi vào .s1post-scan. Giá trị này sẽ không bị nhắc nữa.'), { kind: 'ok' });
    // Bản đang chờ vì bị chặn thì giờ lưu được.
    for (const { open } of opened) {
      if (open?.dirty && open.saved && useSettings.getState().autoSave) await saveDoc(open.id);
    }
  });
}

export async function ignoreWithReason(findings: ScanFinding[]): Promise<void> {
  const reason = await openDialog<string>((close) => <ReasonDialog close={close} />);
  if (reason !== undefined) await ignore(findings, reason);
}
