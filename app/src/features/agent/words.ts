import type { AgentStepView, AgentWorking } from '@/engine/api';
import { settingName } from '@/features/parts/settingWords';
import { t } from '@/i18n';
import { namedOr } from '@/ui/ItemName';

/** What a running call is doing, as a sentence about the agent. */
export function doing({ by, tool, about, waiting }: AgentWorking): string {
  const values = { agent: by, item: about || t('the workspace') };
  if (waiting) return t('{agent} is waiting for your answer', values);
  switch (tool) {
    case 'edit':
    case 'replace_text':
    case 'move':
    case 'delete':
    case 'create':
    case 'set_variables':
    case 'apply_spec':
      return t('{agent} is editing {item}', values);
    case 'compare_spec':
      return t('{agent} is comparing {item} with its specification', values);
    case 'send_request':
      return t('{agent} is sending {item}', values);
    case 'run_tests':
      return t('{agent} is running {item}', values);
    default:
      return t('{agent} is reading {item}', values);
  }
}

/** What an agent did, in the past tense. */
export function did(step: AgentStepView): string {
  const name = namedOr(step.name);
  switch (step.kind) {
    case 'edit':
      return t('Edited {name}', { name });
    case 'create':
      return t('Created {name}', { name });
    case 'delete':
      return t('Moved {name} to the trash', { name });
    case 'move':
      return t('Moved {name}', { name });
    case 'variable':
      return t('Set the variable {name}', { name });
    case 'setting':
      return t('Changed the setting {name}', { name: settingName(step.name) });
    default:
      return step.method ? t('Sent {name}', { name }) : t('Ran {name}', { name });
  }
}
