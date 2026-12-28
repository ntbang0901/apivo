import type {
  DotenvChoice,
  FileChoice,
  ImportCounts,
  ImportDone,
  ImportFile,
  Take,
} from '@/engine/api';
import { t } from '@/i18n';
import { isItem } from '@/state/tree';

export interface Choice extends Omit<FileChoice, 'place'> {
  /** Có nhập file này không. */
  on: boolean;
  /** Collection hay folder chứa những gì được nhập, `null` là ở ngoài cùng. */
  place: string | null;
}

/** Lựa chọn đặt sẵn khi vừa đọc xong: nhập hết, không đụng vào thứ đang có. */
export function choiceFor(file: ImportFile, place: string | null): Choice {
  const environment = file.format === 'dotenv' ? file.environments[0] : undefined;
  return {
    file: file.id,
    on: !file.error && !file.coveredBy,
    collections: file.collections.map(() => 'add'),
    environments: environment ? [] : file.environments.map(() => 'add'),
    requests: file.requests.length > 0,
    globals: file.globals.length ? 'missing' : 'skip',
    group: t('Imported'),
    place,
    ...(environment ? { dotenv: dotenvChoice(environment) } : {}),
  };
}

/** Lựa chọn sau khi đọc lại theo cách khác. Bên trong vẫn là những phần đó thì giữ những gì đã chọn. */
export function choiceAfter(before: ImportFile, after: ImportFile, old: Choice): Choice {
  const next = { ...choiceFor(after, old.place), group: old.group ?? t('Imported'), on: old.on };
  if (partsOf(before) !== partsOf(after)) return next;
  const { collections, environments, globals } = old;
  return { ...next, collections, environments, globals };
}

const partsOf = ({ collections, environments, globals }: ImportFile) =>
  JSON.stringify(
    [collections, environments, globals].map((parts) => parts.map(({ name }) => name)),
  );

function dotenvChoice({
  name,
  clash,
  variables,
}: ImportFile['environments'][number]): DotenvChoice {
  return {
    name,
    ...(clash ? { into: clash.id } : {}),
    variables: variables.map((row) => ({
      name: row.name,
      value: row.value ?? '',
      secret: row.secret,
    })),
    watch: false,
  };
}

/** Những phần đang có trong workspace mà bản nhập trùng vào. */
export const clashesIn = (file: ImportFile): number =>
  [...file.collections, ...(file.format === 'dotenv' ? [] : file.environments)].filter(
    ({ clash }) => clash,
  ).length;

/** Áp một cách xử lý cho mọi phần trùng của file, không đụng tới phần người dùng đã bỏ ra. */
export function settleClashes(file: ImportFile, choice: Choice, take: Take): Choice {
  const settle = (found: { clash: unknown }[], takes: Take[]) =>
    takes.map((one, index) => (found[index]?.clash && one !== 'skip' ? take : one));
  return {
    ...choice,
    // Đặt vào trong một collection khác thì không còn gì để thay.
    collections: choice.place ? choice.collections : settle(file.collections, choice.collections),
    environments: settle(file.environments, choice.environments),
  };
}

export interface Totals {
  collections: number;
  environments: number;
  requests: number;
  globals: number;
}

/** Số thứ sẽ được nhập theo lựa chọn hiện tại. */
export function totalsOf(files: ImportFile[], choices: Record<string, Choice>): Totals {
  const totals = { collections: 0, environments: 0, requests: 0, globals: 0 };
  const taken = (takes: Take[]) => takes.filter((take) => take !== 'skip').length;
  for (const file of files) {
    const choice = choices[file.id];
    if (!choice?.on) continue;
    totals.collections += taken(choice.collections);
    totals.environments += choice.dotenv ? 1 : taken(choice.environments);
    totals.requests += choice.requests ? file.requests.length : 0;
    if (choice.globals !== 'skip') {
      const all = choice.globals === 'overwrite';
      totals.globals += file.globals.filter(({ exists }) => all || !exists).length;
    }
  }
  return totals;
}

/** Một thứ thì gọi tên nó, nhiều thứ thì đếm. */
export function describeDone({ items, globals, headerPresets }: ImportDone): string {
  const [only] = items;
  if (only && items.length === 1 && !globals && !headerPresets) return `“${only.name}”`;
  const count = (...kinds: string[]) => items.filter(({ kind }) => kinds.includes(kind)).length;
  return describe({
    collections: count('collection', 'folder'),
    environments: count('environment'),
    requests: items.filter(({ kind }) => isItem(kind)).length,
    globals,
    headerPresets,
  });
}

/** "3 collection, 2 môi trường". Trống khi không có gì. */
export function describe(totals: Totals & { headerPresets?: number }): string {
  const { collections, environments, requests, globals, headerPresets } = totals;
  return [
    collections && t('{count} {count:collection|collections}', { count: collections }),
    requests && t('{count} {count:request|requests}', { count: requests }),
    environments && t('{count} {count:environment|environments}', { count: environments }),
    globals && t('{count} {count:global|globals}', { count: globals }),
    headerPresets && t('{count} {count:header preset|header presets}', { count: headerPresets }),
  ]
    .filter(Boolean)
    .join(', ');
}

/** Bên trong một file có gì. */
export function describeCounts(counts: ImportCounts): string {
  return [
    counts.collections &&
      t('{count} {count:collection|collections}', { count: counts.collections }),
    counts.folders && t('{count} {count:folder|folders}', { count: counts.folders }),
    counts.requests && t('{count} {count:request|requests}', { count: counts.requests }),
    counts.examples && t('{count} {count:example|examples}', { count: counts.examples }),
    counts.environments &&
      t('{count} {count:environment|environments}', { count: counts.environments }),
    counts.variables && t('{count} {count:variable|variables}', { count: counts.variables }),
    counts.headerPresets &&
      t('{count} {count:header preset|header presets}', { count: counts.headerPresets }),
  ]
    .filter(Boolean)
    .join(', ');
}

/** Những gì gửi cho phần ruột: chỉ các file còn được chọn. */
export function toApply(files: ImportFile[], choices: Record<string, Choice>): FileChoice[] {
  return files.flatMap(({ id }) => {
    const choice = choices[id];
    if (!choice?.on) return [];
    const { on: _, place, dotenv, ...rest } = choice;
    const variables = dotenv?.variables
      .map((one) => ({ ...one, name: one.name.trim() }))
      .filter(({ name }) => name);
    return [
      {
        ...rest,
        ...(place ? { place } : {}),
        ...(dotenv && variables ? { dotenv: { ...dotenv, variables } } : {}),
      },
    ];
  });
}

/** Vì sao chưa nhập được, `null` khi không có gì cản. */
export function blockedBy(files: ImportFile[], choices: Record<string, Choice>): string | null {
  for (const { id } of files) {
    const choice = choices[id];
    if (!choice?.on) continue;
    if (choice.requests && !choice.place && !choice.group?.trim()) {
      return t('The new collection needs a name');
    }
    if (choice.dotenv && !choice.dotenv.into && !choice.dotenv.name.trim()) {
      return t('The new environment needs a name');
    }
  }
  return null;
}
