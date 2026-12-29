import type { CheckDoc, Pair, SendReport } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { docOf, editDoc, openDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { showSection } from '@/state/sections';
import { requestOf, useSends } from '@/state/send';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { jsonPath, type Path } from './jsonPath';
import { looksSecret } from './secrets';
import { undoable } from './undo';

export const blankCheck = (row: Partial<CheckDoc> = {}): CheckDoc => ({
  check: 'status',
  path: '',
  is: 'equals',
  value: '200',
  name: '',
  enabled: true,
  ...row,
});

export const jsonCheck = (path: string, is: string, value = ''): CheckDoc =>
  blankCheck({ check: 'json', path, is, value });

/**
 * Broader than `soundsSecret`, because this table is in the workspace file and a wrong guess only loses one
 * comparison.
 */
const SECRET_NAME =
  /token|secret|passw|pwd|api.?key|credential|authori[sz]ation|cookie|session|jwt|private|mat.?khau|mật.?khẩu/i;

/** Beyond this length, comparing character by character just makes the table unreadable. */
const LONGEST = 200;

interface Checked {
  row: CheckDoc;
  /** Only checks the type, because the value looks secret, is too long or would read as a variable. */
  onlyKind: boolean;
}

/** A row checking exactly this value. `raw` is its JSON text. */
export function checkOfValue(path: Path, raw: string): Checked {
  const kind = kindOf(raw);
  const text = kind === 'string' ? (JSON.parse(raw) as string) : raw;
  const onlyKind =
    raw.length > LONGEST ||
    holdsSecret(path, kind, raw) ||
    looksSecret(text) ||
    text.includes('{{');
  const at = jsonPath(path);
  if (onlyKind) return { row: jsonCheck(at, 'type', kind), onlyKind };
  if (kind === 'object' || kind === 'array') {
    return { row: jsonCheck(at, 'equals', compact(raw)), onlyKind };
  }
  // A string looking like a number or `true` is written in quotes, so changing the type fails the test.
  const looksTyped = kind === 'string' && /^(true|false|null|-?\d+(\.\d+)?)$|^".*"$/.test(text);
  return { row: jsonCheck(at, 'equals', looksTyped ? raw : text), onlyKind };
}

/** The table is in a workspace file, so nothing possibly secret may be copied there. */
function holdsSecret(path: Path, kind: string, raw: string): boolean {
  if (kind === 'object' || kind === 'array') {
    const names = raw.matchAll(/"((?:[^"\\]|\\.)*)"\s*:/g);
    if ([...names].some(([, name = '']) => SECRET_NAME.test(name))) return true;
  } else if (kind !== 'string') return false;
  return path.some((part) => typeof part === 'string' && SECRET_NAME.test(part));
}

/** JSON on one line, keeping every digit. */
const compact = (raw: string): string =>
  raw.replace(/("(?:[^"\\]|\\.)*")|\s+/g, (_, string?: string) => string ?? '');

function kindOf(raw: string): 'object' | 'array' | 'string' | 'number' | 'boolean' | 'null' {
  if (raw.startsWith('{')) return 'object';
  if (raw.startsWith('[')) return 'array';
  if (raw.startsWith('"')) return 'string';
  if (raw === 'null') return 'null';
  return raw === 'true' || raw === 'false' ? 'boolean' : 'number';
}

export const headerExists = ({ name }: Pair): CheckDoc =>
  blankCheck({ check: 'header', path: name, is: 'exists', value: '' });

/** A row checking exactly this header's value, `null` when the value should not be in a file. */
export function headerCheck({ name, value, secret }: Pair, received: Pair[]): CheckDoc | null {
  if (secret || looksSecret(value) || value.includes('{{')) return null;
  const isSame = (other: Pair) => other.name.toLowerCase() === name.toLowerCase();
  // A repeated header is read as one comma-joined string.
  if (received.filter(isSame).length > 1) {
    return blankCheck({ check: 'header', path: name, is: 'contains', value });
  }
  // Outer quotes mean "exactly this string", while an `ETag` already has its own.
  const expected = /^".*"$/.test(value) ? JSON.stringify(value) : value;
  return blankCheck({ check: 'header', path: name, is: 'equals', value: expected });
}

export const cookieCheck = (name: string): CheckDoc =>
  blankCheck({ check: 'cookie', path: name, is: 'exists', value: '' });

/** ID of the request this result belongs to, opening it if needed. */
async function requestFor(key: string): Promise<string | null> {
  const isHere = whileHere();
  const id = requestOf(key);
  if (id !== key) {
    // This response shows outside the editor, so open the request to see what the table gained.
    if (!nodeOf(id)) return null;
    openItem(id);
    await openDoc(id);
    if (!isHere()) return null;
  }
  return docOf(id)?.doc.kind === 'request' ? id : null;
}

/** Opens the Checks section of a request, folder or collection. */
export function showChecks(id: string): void {
  openItem(id);
  showSection(
    docOf(id)?.doc.kind === 'request' || nodeOf(id)?.kind === 'request' ? 'request' : 'group',
    id,
    'checks',
  );
}

/** Adds the missing rows to the request's table. `key` is the name of the result being viewed. */
export async function addChecks(key: string, rows: CheckDoc[], note?: string): Promise<void> {
  const id = await requestFor(key);
  if (id === null) return;
  const current = docOf(id)?.doc;
  if (current?.kind !== 'request') return;
  const fresh = rows.filter((row) => !current.checks.some((one) => equal(one, row)));
  if (!fresh.length) return void toast(t('The Checks table already has this row'));
  editDoc<'request'>(id, ({ checks }) => ({ checks: [...checks, ...fresh] }));
  undoable(
    t('Added {count} {count:row|rows} to the Checks table', { count: fresh.length }),
    () =>
      // The user may have edited the table since, so only remove the rows just added.
      editDoc<'request'>(id, ({ checks }) => ({
        checks: checks.filter((row) => !fresh.some((one) => equal(one, row))),
      })),
    { description: note },
  );
}

const contentType = (report: SendReport): string =>
  report.response?.headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '';

/** Adds a sensible set of rows built from the response shown, for the user to trim. */
export async function checksFromResponse(key: string): Promise<void> {
  const report = useSends.getState().reports[key];
  if (!report?.response) return;
  const isHere = whileHere();
  try {
    const rows = await call('check.fromResponse', {
      id: report.id,
      status: report.response.status,
      elapsed: report.elapsed,
      contentType: contentType(report),
    });
    if (!isHere()) return;
    await addChecks(key, rows);
    if (!isHere()) return;
    const id = requestOf(key);
    if (docOf(id)) showChecks(id);
  } catch (error) {
    toastError(t("Couldn't create checks from the response"), error);
  }
}
