import { useEffect } from 'react';
import { create } from 'zustand';
import type { GrpcDefinitionView, GrpcMethod } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { docOf, useDoc } from '@/state/docs';
import { useEnvironment } from '@/state/environments';
import { onEngine } from '@/state/events';
import { useParent } from '@/state/inherited';
import { placeOf } from '@/state/send';
import { useActiveEnvironment, useVariables } from '@/state/variables';

export interface Definition {
  view: GrpcDefinitionView | null;
  loading: boolean;
  /** Could not be read, for example the engine connection was lost. */
  failed: string | null;
}

const NONE: Definition = { view: null, loading: false, failed: null };

/** The protobuf definition in use for each gRPC tab. */
export const useDefinitions = create<Record<string, Definition>>(() => ({}));

const latest = new Map<string, number>();
const asking = new Map<string, { of: string; done: Promise<void> }>();

/** What the user composes that changes the server's answer. */
function inputsOf(id: string): string {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'grpc') return '';
  return JSON.stringify([doc.url, doc.definition, doc.options.serverName]);
}

interface How {
  /** Asks the server when nothing is kept yet. */
  ask?: boolean;
  /** Discards the kept copy. */
  refresh?: boolean;
  /** The app is asking on its own, not a user click. */
  auto?: boolean;
}

export async function readDefinition(id: string, how: How = {}): Promise<void> {
  if (how.ask) {
    const done = read(id, how);
    asking.set(id, { of: inputsOf(id), done });
    return done;
  }
  // Reading the kept copy while asking the server without waiting would discard the server's answer.
  const pending = asking.get(id);
  if (pending && pending.of === inputsOf(id)) await pending.done;
  return read(id, how);
}

async function read(id: string, how: How): Promise<void> {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'grpc') return;
  const { kind: _, ...grpc } = doc;
  const turn = (latest.get(id) ?? 0) + 1;
  latest.set(id, turn);
  const before = useDefinitions.getState()[id] ?? NONE;
  useDefinitions.setState({ [id]: { ...before, loading: true } });
  try {
    const request = { doc: grpc, ...placeOf(id) };
    const view = await call('grpc.definition', { request, ...how });
    if (latest.get(id) !== turn) return;
    useDefinitions.setState({
      [id]: { view: keepReason(before.view, view, how), loading: false, failed: null },
    });
  } catch (error) {
    if (latest.get(id) !== turn) return;
    useDefinitions.setState({ [id]: { ...before, loading: false, failed: errorMessage(error) } });
  }
}

/** Rereading the kept copy must not erase the sentence saying why the last server request failed. */
function keepReason(
  before: GrpcDefinitionView | null,
  view: GrpcDefinitionView,
  { ask }: How,
): GrpcDefinitionView {
  if (ask || view.error || view.services.length || !before?.error) return view;
  return { ...view, error: before.error, ...(before.hint && { hint: before.hint }) };
}

export const methodsOf = (view: GrpcDefinitionView | null | undefined): GrpcMethod[] =>
  view?.services.flatMap((service) => service.methods) ?? [];

const TYPING = 300;

/**
 * The tab's definition, read again when the address, definition source, variables or environment change. Only
 * reads the kept copy and local files; asking the server is {@link readDefinition} with `ask`.
 */
export function useDefinition(id: string): Definition {
  const doc = useDoc<'grpc'>(id);
  const parent = useParent(id);
  const variables = useVariables(parent);
  const environment = useActiveEnvironment();
  const careful = useEnvironment(environment)?.careful;
  const key = JSON.stringify([
    doc?.url,
    doc?.definition,
    doc?.options.serverName,
    parent,
    environment,
    careful,
    variables.map((variable) => [variable.name, variable.value]),
  ]);
  const isKnown = doc !== undefined;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` packs what makes the answer change
  useEffect(() => {
    if (!isKnown) return;
    const known = useDefinitions.getState()[id];
    const timer = setTimeout(() => void readDefinition(id), known ? TYPING : 0);
    // The .proto file may just have been edited in another app.
    const again = () => void readDefinition(id);
    window.addEventListener('focus', again);
    const stop = onEngine('itemsChanged', again);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('focus', again);
      stop();
    };
  }, [id, key, isKnown]);
  return useDefinitions((all) => all[id] ?? NONE);
}
