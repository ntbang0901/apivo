import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import type { AgentScriptView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { focusEditor } from '@/shell/regions';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { toastError } from '@/ui/toast';
import styles from './AgentReview.module.css';
import { readAgents } from './agentState';

/** Shows a script an agent wrote, to approve it or leave it sealed. */
export function review(script: AgentScriptView): void {
  void openDialog<boolean>((close) => <Review script={script} close={close} />).then(
    async (approved) => {
      if (!approved) return;
      try {
        await call('agent.review', { hash: script.hash, approved: true });
      } catch (error) {
        toastError(t("Couldn't approve the script"), error);
      }
      await readAgents();
      // Approved, the notice that opened this is gone.
      requestAnimationFrame(() => {
        if (document.activeElement === document.body) focusEditor();
      });
    },
  );
}

function Review({ script, close }: { script: AgentScriptView; close: (yes: boolean) => void }) {
  const [source] = useState(script.source);
  return (
    <Dialog
      size="lg"
      title={t('Review the script of {name}', { name: namedOr(script.name) })}
      onClose={() => close(false)}
      extra={
        <div className={styles.answers}>
          <Button data-first-focus onClick={() => close(false)}>
            {t('Keep it sealed')}
          </Button>
          <Button variant="primary" onClick={() => close(true)}>
            {t('Approve script')}
          </Button>
        </div>
      }
    >
      <p>
        {t(
          "An agent wrote this script. Until you approve it, it sees ••• instead of secrets, can't use the vault and only sends to addresses you already use. Approve it only if you would have written it yourself.",
        )}
      </p>
      <CodeEditor
        label={t('Script§content')}
        value={source}
        language="javascript"
        fit
        className={styles.script}
      />
    </Dialog>
  );
}
