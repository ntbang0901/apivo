import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { runCommand } from './registry';
import { startCreating } from './workspaces';

/** The banner saying you are in the scratch area, with ways to leave without losing anything. */
export function ScratchStrip({ onLeave }: { onLeave?: () => void }) {
  const run = (work: () => unknown) => () => {
    onLeave?.();
    void work();
  };
  return (
    <Banner
      actions={
        <>
          <Button size="sm" variant="primary" onClick={run(startCreating)}>
            {t('Create a workspace from this…')}
          </Button>
          <Button size="sm" onClick={run(() => runCommand('workspace.absorb'))}>
            {t('Move into an existing workspace…')}
          </Button>
          <Button size="sm" variant="ghost" onClick={run(() => runCommand('export.backup'))}>
            {t('Export to a file…')}
          </Button>
        </>
      }
    >
      {t('This is the scratch space. It only lives on this machine.')}
    </Banner>
  );
}

/** Stands in for parts that need a user-chosen folder. */
export function ScratchOnly() {
  return (
    <Banner
      actions={
        <Button size="sm" variant="primary" onClick={() => void startCreating()}>
          {t('Create a workspace from this…')}
        </Button>
      }
    >
      {t("The scratch space can't do this. Create a workspace from it first.")}
    </Banner>
  );
}
