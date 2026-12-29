import { useEffect, useMemo } from 'react';
import { create } from 'zustand';
import type { VisibleVariable } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from './events';
import { recall, remember, useMemory } from './memory';
import { nameOf, nodeOf, pathTo, useTree } from './tree';
import { TRIAL, useTrials } from './trials';
import { VAULT, vaultItemOf, vaultVariable } from './vault';

const KEY = 'environment';
const NONE: VisibleVariable[] = [];

export function activeEnvironment(): string | null {
  const id = recall<string | null>(KEY, null);
  return nodeOf(id) ? id : null;
}

export function useActiveEnvironment(): string | null {
  const [id] = useMemory<string | null>(KEY, null);
  return useTree((state) => (id && state.nodes[id] ? id : null));
}

/** Choosing "no environment" is a choice, recorded differently from never choosing. */
export function chooseEnvironment(id: string | null): void {
  remember(KEY, id ?? '');
}

export const hasChosenEnvironment = (): boolean => recall<string | null>(KEY, null) !== null;

const useCache = create<{ lists: Record<string, VisibleVariable[]>; version: number }>(() => ({
  lists: {},
  version: 0,
}));

const refresh = () => useCache.setState(({ version }) => ({ version: version + 1 }));
onEngine('valuesChanged', refresh);
onEngine('vaultChanged', refresh);
onEngine('itemsChanged', refresh);
onEngine('resync', refresh);

export interface Where {
  collection: string | null;
  environment: string | null;
}

/**
 * The list remembers which place it was computed for, so the variable card knows where a new variable can go.
 */
const places = new WeakMap<VisibleVariable[], Where>();
export const whereOf = (list: VisibleVariable[]): Where =>
  places.get(list) ?? { collection: null, environment: activeEnvironment() };

/**
 * The variables usable at a place in the tree, higher priority first, then trial values. `place` is any ID
 * inside the collection being edited. Without `chosen` it uses the active environment.
 */
export function useVariables(place: string | null, chosen?: string | null): VisibleVariable[] {
  const active = useActiveEnvironment();
  const environment = chosen === undefined ? active : chosen;
  const root = useTree(({ nodes }) => (place ? (pathTo(place, nodes)[0]?.id ?? null) : null));
  const collection = useTree(({ nodes }) =>
    root && nodes[root]?.kind === 'collection' ? root : null,
  );
  const trials = useTrials();
  const key = `${currentWorkspace()} ${root ?? ''} ${environment ?? ''}`;
  const version = useCache((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means read again
  useEffect(() => {
    const params = {
      ...(root ? { item: root } : {}),
      ...(environment ? { environment } : {}),
    };
    call('variables.visible', params)
      .then((list) => useCache.setState(({ lists }) => ({ lists: { ...lists, [key]: list } })))
      .catch(() => {});
  }, [key, root, environment, version]);
  const found = useCache((state) => state.lists[key]) ?? NONE;
  return useMemo(() => {
    const list = [...found, ...tried(trials, found)];
    places.set(list, { collection, environment });
    return list;
  }, [found, trials, collection, environment]);
}

/** Once declared somewhere the trial value is no longer used. */
const tried = (trials: Record<string, string>, found: VisibleVariable[]): VisibleVariable[] =>
  Object.entries(trials)
    .filter(([name]) => !findVariable(found, name))
    .map(([name, value]) => ({
      name,
      value,
      secret: false,
      origin: 'globals',
      scope: TRIAL,
      scopeName: '',
      shadowed: false,
      empty: value === '',
      fromVault: null,
    }));

/** The holder's name, shown to users. */
export function originOf({ origin, scope, scopeName }: VisibleVariable): string {
  if (scope === TRIAL) return t('Temporary value');
  if (scope === VAULT) return t('Vault');
  const name = nameOf({ id: scope, name: scopeName });
  return origin === 'dataset' ? t('Dataset {name}', { name }) : name;
}

/** The variable actually used when writing `{{name}}`. */
export function findVariable(list: VisibleVariable[], name: string): VisibleVariable | undefined {
  const item = vaultItemOf(name);
  const wanted = item === null ? name : vaultVariable(item);
  return list.find((variable) => variable.name === wanted && !variable.shadowed);
}
