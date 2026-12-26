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

/** Một lần cất ở một workspace. `root` thiếu là workspace đang mở. */
export interface Done {
  root?: string | undefined;
  moved: ScanMoved;
}

/** Cất các chỗ đã chỉ. Ở workspace đang mở thì cả bản đang sửa cũng được đổi theo. */
export async function move(
  spots: ScanSpotRef[],
  target: VaultTarget | { kind: 'variable' },
  root?: string,
): Promise<ScanMoved> {
  const chosen = spots.map(({ item, pointer, from }) => ({ item, pointer, from }));
  if (root) return call('scan.move', { root, drafts: [], places: chosen, target });
  return changeTogether(async (drafts) => {
    const result = await call('scan.move', { drafts, places: chosen, target });
    return { result, items: result.items };
  });
}

async function undoOne({ root, moved: { undo: token } }: Done): Promise<number> {
  if (root) return (await call('scan.undo', { root, token, drafts: [] })).changed.length;
  return changeTogether(async (drafts) => {
    const result = await call('scan.undo', { token, drafts });
    return { result: result.changed.length, items: result.items };
  });
}

async function takeBack(done: Done[]): Promise<void> {
  await attempt(t('Chưa hoàn tác được'), async () => {
    let changed = 0;
    for (const one of done.toReversed()) changed += await undoOne(one);
    if (changed) {
      toast(t('{count} mục đã được sửa tiếp nên để nguyên', { count: changed }), {
        kind: 'warn',
      });
    }
  });
}

export function announce(done: Done[]): void {
  const moved = done.flatMap((one) => one.moved.moved);
  const left = done.flatMap((one) => one.moved.left);
  const count = moved.reduce((sum, one) => sum + one.places, 0);
  const names = [...new Set(moved.map((one) => one.name))].join(', ');
  const title = t('Đã cất vào {name}, thay {count} chỗ', { name: names, count });
  const [first] = left;
  undoable(title, () => takeBack(done), {
    description: first
      ? t('Còn {count} chỗ chưa thay được, ví dụ trong “{name}”. Hãy sửa tay.', {
          count: left.length,
          name: first.name,
        })
      : undefined,
  });
}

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
