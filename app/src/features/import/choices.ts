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
  /** Whether to import this file. */
  on: boolean;
  /** The collection or folder that receives the import, `null` for the top level. */
  place: string | null;
  /**
   * A specification whose collection is updated instead of imported again: that collection. Empty
   * once the user chose otherwise.
   */
  update?: string;
}

/** The collection this file updates rather than adds to. */
export const updating = (choice: Choice | undefined): string =>
  choice?.on && !choice.place && choice.collections[0] !== 'skip' ? (choice.update ?? '') : '';

export interface Update {
  collection: string;
  source: string;
}

/** The collections to compare with what was read, instead of writing it. */
export const updatesOf = (files: ImportFile[], choices: Record<string, Choice>): Update[] =>
  files.flatMap(({ id, update }) =>
    update && updating(choices[id])
      ? [{ collection: update.collection, source: update.source }]
      : [],
  );

/** The choices preset right after reading: import everything, touch nothing that exists. */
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
    ...(file.update?.linked ? { update: file.update.collection } : {}),
  };
}

/**
 * The choices after rereading another way. If the contents are still the same parts, keep what was chosen.
 */
export function choiceAfter(before: ImportFile, after: ImportFile, old: Choice): Choice {
  const next = { ...choiceFor(after, old.place), group: old.group ?? t('Imported'), on: old.on };
  if (partsOf(before) !== partsOf(after)) return next;
  const { collections, environments, globals, update } = old;
  return { ...next, collections, environments, globals, ...(update !== undefined && { update }) };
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

/** The parts in the workspace that the import clashes with. */
export const clashesIn = (file: ImportFile): number =>
  [...file.collections, ...(file.format === 'dotenv' ? [] : file.environments)].filter(
    ({ clash }) => clash,
  ).length;

/** Applies one treatment to every clash of the file, leaving parts the user removed. */
export function settleClashes(file: ImportFile, choice: Choice, take: Take): Choice {
  const settle = (found: { clash: unknown }[], takes: Take[]) =>
    takes.map((one, index) => (found[index]?.clash && one !== 'skip' ? take : one));
  return {
    ...choice,
    // Placed inside another collection there is nothing left to replace.
    collections: choice.place ? choice.collections : settle(file.collections, choice.collections),
    environments: settle(file.environments, choice.environments),
    ...(choice.update ? { update: '' } : {}),
  };
}

export interface Totals {
  collections: number;
  environments: number;
  requests: number;
  globals: number;
}

/** The number of things to be imported with the current choices. */
export function totalsOf(files: ImportFile[], choices: Record<string, Choice>): Totals {
  const totals = { collections: 0, environments: 0, requests: 0, globals: 0 };
  const taken = (takes: Take[]) => takes.filter((take) => take !== 'skip').length;
  for (const file of files) {
    const choice = choices[file.id];
    if (!choice?.on) continue;
    totals.collections += taken(choice.collections.slice(updating(choice) ? 1 : 0));
    totals.environments += choice.dotenv ? 1 : taken(choice.environments);
    totals.requests += choice.requests ? file.requests.length : 0;
    if (choice.globals !== 'skip') {
      const all = choice.globals === 'overwrite';
      totals.globals += file.globals.filter(({ exists }) => all || !exists).length;
    }
  }
  return totals;
}

/** One thing is named, several are counted. */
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

/** "3 collections, 2 environments". Empty when there is nothing. */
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

/** What a file holds. */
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

/** What is sent to the engine: only files still chosen. */
export function toApply(files: ImportFile[], choices: Record<string, Choice>): FileChoice[] {
  return files.flatMap(({ id }) => {
    const choice = choices[id];
    if (!choice?.on) return [];
    const { on: _, place, dotenv, update: __, ...rest } = choice;
    if (updating(choice)) rest.collections = rest.collections.with(0, 'skip');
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

/** Why importing is not possible yet, `null` when nothing is in the way. */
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
