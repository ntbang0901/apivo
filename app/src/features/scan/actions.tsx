import type { ScanFinding, ScanMoved, ScanSpotRef } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { changeTogether, docOf, saveDoc } from '@/state/docs';
import { useSettings } from '@/state/settings';
import { withVault } from '@/state/vault';
import { openDialog } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { ReasonDialog, VaultDialog, type VaultTarget } from './dialogs';

const places = (findings: ScanFinding[]): ScanSpotRef[] =>
  findings.map(({ item, pointer, from }) => ({ item, pointer, from }));

function move(findings: ScanFinding[], target: VaultTarget | { kind: 'variable' }) {
  return changeTogether(async (drafts) => {
    const result = await call('scan.move', { drafts, places: places(findings), target });
    return { result, items: result.items };
  });
}

async function takeBack(token: string): Promise<void> {
  await attempt(t('Chưa hoàn tác được'), async () => {
    const changed = await changeTogether(async (drafts) => {
      const result = await call('scan.undo', { token, drafts });
      return { result: result.changed, items: result.items };
    });
    if (changed.length) {
      toast(t('{count} mục đã được sửa tiếp nên để nguyên', { count: changed.length }), {
        kind: 'warn',
      });
    }
  });
}

function announce({ moved, left, undo }: ScanMoved): void {
  const count = moved.reduce((sum, one) => sum + one.places, 0);
  const names = moved.map((one) => one.name).join(', ');
  const title = t('Đã cất vào {name}, thay {count} chỗ', { name: names, count });
  const [first] = left;
  undoable(title, () => takeBack(undo), {
    description: first
      ? t('Còn {count} chỗ chưa thay được, ví dụ trong “{name}”. Hãy sửa tay.', {
          count: left.length,
          name: first.name,
        })
      : undefined,
  });
}

export async function keepInVariable(findings: ScanFinding[]): Promise<void> {
  const result = await attempt(t('Chưa cất được'), () => move(findings, { kind: 'variable' }));
  if (result) announce(result);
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
  const result = await attempt(t('Chưa cất được'), () => withVault(() => move([finding], target)));
  if (result) announce(result);
}

export async function ignore(findings: ScanFinding[], reason = ''): Promise<void> {
  await attempt(t('Chưa bỏ qua được'), async () => {
    const id = findings[0]?.item;
    const open = id ? docOf(id) : undefined;
    const items = open ? [{ id: open.id, doc: open.doc }] : id ? [{ id }] : [];
    await call('scan.ignore', { items, places: places(findings), reason });
    toast(t('Đã ghi vào .s1post-scan. Giá trị này sẽ không bị nhắc nữa.'), { kind: 'ok' });
    // Bản đang chờ vì bị chặn thì giờ lưu được.
    if (open?.dirty && open.saved && useSettings.getState().autoSave) await saveDoc(open.id);
  });
}

export async function ignoreWithReason(findings: ScanFinding[]): Promise<void> {
  const reason = await openDialog<string>((close) => <ReasonDialog close={close} />);
  if (reason !== undefined) await ignore(findings, reason);
}
