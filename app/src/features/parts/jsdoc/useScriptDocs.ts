import type { Extension } from '@codemirror/state';
import { useMemo } from 'react';
import type { ScriptPhase, Scripts } from '@/engine/api';
import { t } from '@/i18n';
import { useLevels } from '@/state/inherited';
import { type OuterScript, outerScripts } from './functions';
import { jsdocTooltips } from './tooltips';

/** Phần thêm cho khung soạn script: hàm của nó và của các cấp chứa nó, kèm tài liệu. */
export function useScriptDocs(id: string, phase: ScriptPhase, scripts: Scripts): Extension {
  const levels = useLevels(id);
  // Script sau response thấy cả những gì các script trước khi gửi đã để lại.
  const own = phase === 'afterResponse' ? scripts.beforeRequest : '';
  return useMemo(() => {
    const phases: ScriptPhase[] =
      phase === 'afterResponse' ? ['afterResponse', 'beforeRequest'] : ['beforeRequest'];
    const outer: OuterScript[] = own ? [{ from: t('Trước khi gửi'), code: own }] : [];
    for (const one of phases) {
      for (const level of levels) {
        if (level.scripts[one]) outer.push({ from: level.name, code: level.scripts[one] });
      }
    }
    return [outerScripts.of(outer), jsdocTooltips];
  }, [levels, own, phase]);
}
