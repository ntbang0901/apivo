import { create } from 'zustand';
import type {
  AddedCookies,
  CookieDraft,
  CookieProblem,
  CookieSlot,
  CookieView,
} from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { copyText } from '@/ui/copy';
import { toast } from '@/ui/toast';
import { useCookieDomain } from '../parts/cookies';
import { attempt } from '../parts/items';
import { type Domain, domainsOf, headerOf, keyOf, slotOf } from './domains';

/** Kho cookie như phần ruột đang giữ. `null` là chưa đọc lần nào. */
export const useJar = create<{ cookies: CookieView[] | null; problem: string | null }>(() => ({
  cookies: null,
  problem: null,
}));

let run = 0;

export async function readJar(): Promise<void> {
  const mine = ++run;
  try {
    const cookies = await call('cookies.list');
    if (mine === run) useJar.setState({ cookies, problem: null });
  } catch (error) {
    if (mine === run) useJar.setState({ problem: errorMessage(error) });
  }
}

const follow = () => {
  if (useJar.getState().cookies) void readJar();
};
onEngine('cookiesChanged', follow);
onEngine('resync', follow);
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  run++;
  moved.clear();
  useJar.setState({ cookies: null, problem: null });
  useCookieDomain.setState({ domain: null });
});

/** Trả về ô đang sai, hoặc `null` khi đã ghi xong. */
export async function addCookie(cookie: CookieDraft): Promise<CookieProblem | null> {
  const problem = await call('cookies.put', { cookie });
  if (!problem) await readJar();
  return problem;
}

const moved = new Map<string, CookieSlot>();

/** Kho phân biệt cookie bằng tên, tên miền và đường dẫn, nên sửa một trong ba là cookie đổi chỗ. */
export function slotNow(key: string): string {
  const next = moved.get(key);
  return next ? slotNow(keyOf(next)) : key;
}

let lastChange: Promise<unknown> = Promise.resolve();

/**
 * Sửa vài ô của một cookie. Các lần sửa nối đuôi nhau và đọc lại cookie ngay trước khi ghi, để hai ô
 * sửa sát nhau, hay một response vừa đặt giá trị mới, không ghi đè lên nhau.
 */
export function changeCookie(
  slot: CookieSlot,
  change: Partial<CookieDraft>,
): Promise<CookieProblem | null> {
  const run = lastChange.then(async () => {
    const key = slotNow(keyOf(slot));
    const now = (await call('cookies.list')).find((one) => keyOf(one) === key);
    if (!now) throw new Error(t('Cookie này không còn trong kho'));
    const { created: _, ...draft } = now;
    const next = { ...draft, ...change };
    const problem = await call('cookies.put', { cookie: next, replaces: slotOf(now) });
    if (problem) return problem;
    if (keyOf(next) !== key) {
      moved.delete(keyOf(next));
      moved.set(key, slotOf(next));
    }
    await readJar();
    return null;
  });
  lastChange = run.catch(() => {});
  return run;
}

const undoing = (remove: CookieSlot[], cookies: CookieView[]) => ({
  label: t('Hoàn tác'),
  run: () =>
    void attempt(t('Chưa hoàn tác được'), async () => {
      await call('cookies.restore', { remove, cookies });
      await readJar();
    }),
});

export async function removeCookies(cookies: CookieView[]): Promise<void> {
  if (!cookies.length) return;
  const removed = await attempt(t('Chưa xóa được'), () =>
    call('cookies.remove', { slots: cookies.map(slotOf) }),
  );
  if (!removed) return;
  await readJar();
  const [first] = removed;
  toast(
    removed.length === 1 && first
      ? t('Đã xóa cookie “{name}”', { name: first.name })
      : t('Đã xóa {count} cookie', { count: removed.length }),
    { action: undoing([], removed) },
  );
}

/** Xóa cả tên miền, rồi đứng ở tên miền kế bên. */
export async function removeDomain({ name, cookies }: Domain): Promise<void> {
  const names = domainsOf(useJar.getState().cookies ?? []).map((domain) => domain.name);
  const at = names.indexOf(name);
  await removeCookies(cookies);
  useCookieDomain.setState({ domain: names[at + 1] ?? names[at - 1] ?? null });
}

/** Kể lại một lần thêm nhiều cookie, gồm cả những dòng không dùng được. */
export async function announceAdded({ added, replaced, skipped }: AddedCookies): Promise<void> {
  await readJar();
  const [first] = added;
  if (first) useCookieDomain.setState({ domain: first.domain });
  const lines = skipped
    .slice(0, 3)
    .map(({ line, reason }) => t('dòng {line}: {reason}', { line, reason }));
  const more = skipped.length > lines.length ? '…' : '';
  toast(t('Đã thêm {count} cookie', { count: added.length }), {
    kind: skipped.length ? 'warn' : 'ok',
    description: skipped.length
      ? t('Bỏ qua {count} dòng: {lines}', { count: skipped.length, lines: lines.join('; ') + more })
      : undefined,
    action: undoing(added, replaced),
  });
}

const FILE_TYPES = [{ name: 'cookies.txt', extensions: ['txt'] }];

export async function importCookies(): Promise<void> {
  await attempt(t('Chưa nhập được cookie'), async () => {
    const [path] = await platform.pickFiles({
      title: t('Chọn file cookies.txt'),
      types: FILE_TYPES,
    });
    if (path) await announceAdded(await call('cookies.import', { path }));
  });
}

/** Có `domain` thì chỉ xuất tên miền đó. */
export async function exportCookies(domain?: string): Promise<void> {
  await attempt(t('Chưa xuất được cookie'), async () => {
    const path = await platform.pickSavePath({
      title: t('Xuất cookie thành file'),
      name: domain ? `cookies-${domain.replaceAll(':', '-')}.txt` : 'cookies.txt',
    });
    if (!path) return;
    const count = await call('cookies.export', { path, ...(domain ? { domain } : {}) });
    toast(t('Đã xuất {count} cookie', { count }), {
      kind: 'ok',
      description: t(
        'Ai có file này thì dùng được phiên đăng nhập trong đó. SameSite và cookie đã hết hạn không có trong file.',
      ),
      action: { label: t('Hiện file'), run: () => void platform.reveal(path) },
    });
  });
}

export function copyHeader(cookies: CookieView[]): void {
  void copyText(headerOf(cookies, Date.now()), t('Đã chép nội dung header Cookie'));
}
