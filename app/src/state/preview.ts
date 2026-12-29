import { useEffect, useState } from 'react';
import { create } from 'zustand';
import type { Doc, PreviewView } from '@/engine/api';
import { call, currentWorkspace } from '@/engine/client';
import { docOf, useDoc, useDocs } from './docs';
import { onEngine } from './events';
import { useParent } from './inherited';
import { outgoingOf } from './send';
import { useSettings } from './settings';
import { useActiveEnvironment, useVariables } from './variables';

const DELAY = 200;

/** Changes outside the document being edited that the request sent still depends on. */
const useOutside = create(() => ({ version: 0 }));
const stale = () => useOutside.setState(({ version }) => ({ version: version + 1 }));
onEngine('cookiesChanged', stale);
onEngine('itemsChanged', stale);
onEngine('resync', stale);

interface Asked {
  inputs: unknown[];
  at: number;
  view: Promise<PreviewView | null>;
}

/** The last question of each request, so the tab count and the table below ask the engine once. */
const asked = new Map<string, Asked>();

/**
 * The last preview of each request, so a rebuilt tab has its counts at once and does not push the sections
 * beside them.
 */
const seen = new Map<string, { doc: Doc; view: PreviewView | null }>();

// Both leave the document as it is, body included.
useDocs.subscribe(({ docs }) => {
  for (const id of asked.keys()) if (!docs[id]) asked.delete(id);
  for (const id of seen.keys()) if (!docs[id]) seen.delete(id);
});

function ask(id: string, inputs: unknown[]): Promise<PreviewView | null> {
  const last = asked.get(id);
  // Only shared within one wait: longer, and something not in `inputs` may have changed.
  const isShared =
    last &&
    Date.now() - last.at < DELAY &&
    last.inputs.length === inputs.length &&
    last.inputs.every((one, index) => one === inputs[index]);
  if (isShared) return last.view;
  const outgoing = outgoingOf(id);
  const view = outgoing
    ? call('request.preview', outgoing).catch(() => null)
    : Promise.resolve(null);
  asked.set(id, { inputs, at: Date.now(), view });
  return view;
}

/**
 * The request that will really be sent: variables substituted, with authorization and the app's added
 * headers.
 */
export function usePreview(id: string): PreviewView | null {
  const doc = useDoc(id);
  const parent = useParent(id);
  const environment = useActiveEnvironment();
  const variables = useVariables(parent);
  const settings = useSettings();
  const outside = useOutside((state) => state.version);
  const [view, setView] = useState<PreviewView | null>(() => {
    const last = seen.get(id);
    return last && last.doc === doc ? last.view : null;
  });
  useEffect(() => {
    let dropped = false;
    const timer = setTimeout(
      async () => {
        // Each place has its own variable array but shared elements, so compare variables, not arrays.
        const inputs = [
          currentWorkspace(),
          doc,
          parent,
          environment,
          settings,
          outside,
          ...variables,
        ];
        const next = await ask(id, inputs);
        if (doc && docOf(id)) seen.set(id, { doc, view: next });
        if (!dropped) setView(next);
        // The first time, nobody has typed anything that would be worth waiting for.
      },
      seen.has(id) ? DELAY : 0,
    );
    return () => {
      dropped = true;
      clearTimeout(timer);
    };
  }, [id, doc, parent, environment, variables, settings, outside]);
  return view;
}
