import type { Extension } from '@codemirror/state';
import { useMemo } from 'react';
import type { ScriptPhase, Scripts } from '@/engine/api';
import { t } from '@/i18n';
import { useLevels } from '@/state/inherited';
import { type OuterScript, outerScripts } from './functions';
import { jsdocTooltips } from './tooltips';

/** The extension of a script editor: its functions and those of the levels holding it, with docs. */
export function useScriptDocs(id: string, phase: ScriptPhase, scripts: Scripts): Extension {
  const levels = useLevels(id);
  // A post-response script sees everything the pre-request scripts left behind.
  const own = phase === 'afterResponse' ? scripts.beforeRequest : '';
  return useMemo(() => {
    const phases: ScriptPhase[] =
      phase === 'afterResponse' ? ['afterResponse', 'beforeRequest'] : ['beforeRequest'];
    const outer: OuterScript[] = own ? [{ from: t('Pre-request'), code: own }] : [];
    for (const one of phases) {
      for (const level of levels) {
        if (level.scripts[one]) outer.push({ from: level.name, code: level.scripts[one] });
      }
    }
    return [outerScripts.of(outer), jsdocTooltips];
  }, [levels, own, phase]);
}
