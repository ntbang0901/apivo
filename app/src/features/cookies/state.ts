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

/** The cookie store as the engine holds it. `null` means never read. */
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

/** Returns the field at fault, or `null` when saved. */
export async function addCookie(cookie: CookieDraft): Promise<CookieProblem | null> {
  const problem = await call('cookies.put', { cookie });
  if (!problem) await readJar();
  return problem;
}

const moved = new Map<string, CookieSlot>();

/** The store identifies cookies by name, domain and path, so editing any of them moves the cookie. */
export function slotNow(key: string): string {
  const next = moved.get(key);
  return next ? slotNow(keyOf(next)) : key;
}

let lastChange: Promise<unknown> = Promise.resolve();

/**
 * Edits some fields of one cookie. Edits queue and re-read the cookie right before writing, so two quick
 * edits, or a response setting a new value, do not overwrite each other.
 */
export function changeCookie(
  slot: CookieSlot,
  change: Partial<CookieDraft>,
): Promise<CookieProblem | null> {
  const run = lastChange.then(async () => {
    const key = slotNow(keyOf(slot));
    const now = (await call('cookies.list')).find((one) => keyOf(one) === key);
    if (!now) throw new Error(t('This cookie is no longer in the jar'));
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
  label: t('Undo'),
  run: () =>
    void attempt(t("Couldn't undo"), async () => {
      await call('cookies.restore', { remove, cookies });
      await readJar();
    }),
});

export async function removeCookies(cookies: CookieView[]): Promise<void> {
  if (!cookies.length) return;
  const removed = await attempt(t("Couldn't delete it"), () =>
    call('cookies.remove', { slots: cookies.map(slotOf) }),
  );
  if (!removed) return;
  await readJar();
  const [first] = removed;
  toast(
    removed.length === 1 && first
      ? t('Deleted cookie “{name}”', { name: first.name })
      : t('Deleted {count} {count:cookie|cookies}', { count: removed.length }),
    { action: undoing([], removed) },
  );
}

/** Deletes a whole domain, then lands on the neighbouring one. */
export async function removeDomain({ name, cookies }: Domain): Promise<void> {
  const names = domainsOf(useJar.getState().cookies ?? []).map((domain) => domain.name);
  const at = names.indexOf(name);
  await removeCookies(cookies);
  useCookieDomain.setState({ domain: names[at + 1] ?? names[at - 1] ?? null });
}

/** Reports a bulk add, including the lines that could not be used. */
export async function announceAdded({ added, replaced, skipped }: AddedCookies): Promise<void> {
  await readJar();
  const [first] = added;
  if (first) useCookieDomain.setState({ domain: first.domain });
  const lines = skipped
    .slice(0, 3)
    .map(({ line, reason }) => t('line {line}: {reason}', { line, reason }));
  const more = skipped.length > lines.length ? '…' : '';
  toast(t('Added {count} {count:cookie|cookies}', { count: added.length }), {
    kind: skipped.length ? 'warn' : 'ok',
    description: skipped.length
      ? t('Skipped {count} {count:line|lines}: {lines}', {
          count: skipped.length,
          lines: lines.join('; ') + more,
        })
      : undefined,
    action: undoing(added, replaced),
  });
}

const FILE_TYPES = [{ name: 'cookies.txt', extensions: ['txt'] }];

export async function importCookies(): Promise<void> {
  await attempt(t("Couldn't import cookies"), async () => {
    const [path] = await platform.pickFiles({
      title: t('Choose a cookies.txt file'),
      types: FILE_TYPES,
    });
    if (path) await announceAdded(await call('cookies.import', { path }));
  });
}

/** With `domain` only that domain is exported. */
export async function exportCookies(domain?: string): Promise<void> {
  await attempt(t("Couldn't export cookies"), async () => {
    const path = await platform.pickSavePath({
      title: t('Export cookies to a file'),
      name: domain ? `cookies-${domain.replaceAll(':', '-')}.txt` : 'cookies.txt',
    });
    if (!path) return;
    const count = await call('cookies.export', { path, ...(domain ? { domain } : {}) });
    toast(t('Exported {count} {count:cookie|cookies}', { count }), {
      kind: 'ok',
      description: t(
        "Anyone with this file can use the sessions in it. SameSite and expired cookies aren't in the file.",
      ),
      action: { label: t('Show file'), run: () => void platform.reveal(path) },
    });
  });
}

export function copyHeader(cookies: CookieView[]): void {
  void copyText(headerOf(cookies, Date.now()), t('Cookie header copied'));
}
