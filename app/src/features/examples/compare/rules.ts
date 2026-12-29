import type { CompareRules, ExampleDoc } from '@/engine/api';
import { ownerOf } from '@/state/examples';
import { amendExample } from '../../parts/examples';
import { undoable } from '../../parts/undo';

/** Computed from the newest rules, since the user may click again before the previous click is written. */
export type RulesChange = (rules: CompareRules) => CompareRules;

export const NO_RULES: CompareRules = { ignored: [], anyOrder: false, key: '', keyOrder: false };

/**
 * Changes the rules kept with an example. Saved at once, since it is a button press rather than text being
 * written.
 */
export async function changeRules(
  { id }: ExampleDoc,
  change: RulesChange,
  title: string,
): Promise<void> {
  // Requests following an original share its examples, so the rules are written where the example lives.
  const request = ownerOf(id);
  if (!request) return;
  const old = await amendExample(request, id, ({ rules }) => ({ rules: change(rules) }));
  if (old) undoable(title, () => amendExample(request, id, () => ({ rules: old.rules })));
}

export const withIgnored = (rules: CompareRules, place: string): CompareRules => ({
  ...rules,
  ignored: [...new Set([...rules.ignored, place])],
});

export const withoutIgnored = (rules: CompareRules, place: string): CompareRules => ({
  ...rules,
  ignored: rules.ignored.filter((one) => one !== place),
});
