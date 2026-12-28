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

/** Rộng hơn `soundsSecret`, vì bảng này nằm trong file workspace, đoán nhầm chỉ mất một phép so. */
const SECRET_NAME =
  /token|secret|passw|pwd|api.?key|credential|authori[sz]ation|cookie|session|jwt|private|mat.?khau|mật.?khẩu/i;

/** Giá trị dài hơn mức này thì so từng chữ chỉ làm bảng khó đọc. */
const LONGEST = 200;

interface Checked {
  row: CheckDoc;
  /** Chỉ kiểm tra kiểu, vì giá trị trông như bí mật, quá dài, hoặc sẽ bị hiểu là biến. */
  onlyKind: boolean;
}

/** Dòng kiểm tra đúng giá trị này. `raw` là chữ JSON của nó. */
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
  // Chuỗi trông như số hay `true` viết trong ngoặc kép, để đổi kiểu thì test hỏng.
  const looksTyped = kind === 'string' && /^(true|false|null|-?\d+(\.\d+)?)$|^".*"$/.test(text);
  return { row: jsonCheck(at, 'equals', looksTyped ? raw : text), onlyKind };
}

/** Bảng nằm trong file của workspace, nên không được chép vào đó thứ có thể là bí mật. */
function holdsSecret(path: Path, kind: string, raw: string): boolean {
  if (kind === 'object' || kind === 'array') {
    const names = raw.matchAll(/"((?:[^"\\]|\\.)*)"\s*:/g);
    if ([...names].some(([, name = '']) => SECRET_NAME.test(name))) return true;
  } else if (kind !== 'string') return false;
  return path.some((part) => typeof part === 'string' && SECRET_NAME.test(part));
}

/** JSON trên một dòng, giữ nguyên từng chữ số. */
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

/** Dòng kiểm tra đúng giá trị của header này, `null` khi giá trị đó không nên nằm trong file. */
export function headerCheck({ name, value, secret }: Pair, received: Pair[]): CheckDoc | null {
  if (secret || looksSecret(value) || value.includes('{{')) return null;
  const isSame = (other: Pair) => other.name.toLowerCase() === name.toLowerCase();
  // Header lặp lại được đọc thành một chuỗi nối bằng dấu phẩy.
  if (received.filter(isSame).length > 1) {
    return blankCheck({ check: 'header', path: name, is: 'contains', value });
  }
  // Cặp ngoặc kép ngoài cùng nghĩa là "đúng chuỗi này", mà `ETag` thì có sẵn ngoặc của nó.
  const expected = /^".*"$/.test(value) ? JSON.stringify(value) : value;
  return blankCheck({ check: 'header', path: name, is: 'equals', value: expected });
}

export const cookieCheck = (name: string): CheckDoc =>
  blankCheck({ check: 'cookie', path: name, is: 'exists', value: '' });

/** ID của request mà kết quả này thuộc về, sau khi mở nó ra nếu cần. */
async function requestFor(key: string): Promise<string | null> {
  const isHere = whileHere();
  const id = requestOf(key);
  if (id !== key) {
    // Response này hiện ở ngoài khung soạn, nên mở request ra để thấy bảng vừa được thêm gì.
    if (!nodeOf(id)) return null;
    openItem(id);
    await openDoc(id);
    if (!isHere()) return null;
  }
  return docOf(id)?.doc.kind === 'request' ? id : null;
}

/** Mở mục Kiểm tra của request, folder hoặc collection. */
export function showChecks(id: string): void {
  openItem(id);
  showSection(
    docOf(id)?.doc.kind === 'request' || nodeOf(id)?.kind === 'request' ? 'request' : 'group',
    id,
    'checks',
  );
}

/** Thêm vào bảng của request những dòng chưa có. `key` là tên của kết quả đang xem. */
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
      // Người dùng có thể đã sửa bảng tiếp, nên chỉ bỏ đúng những dòng vừa thêm.
      editDoc<'request'>(id, ({ checks }) => ({
        checks: checks.filter((row) => !fresh.some((one) => equal(one, row))),
      })),
    { description: note },
  );
}

const contentType = (report: SendReport): string =>
  report.response?.headers.find(({ name }) => name.toLowerCase() === 'content-type')?.value ?? '';

/** Thêm một bộ dòng hợp lý dựng từ response đang xem, để người dùng bỏ bớt. */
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
