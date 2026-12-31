import { ArrowLeft, ArrowRightLeft, Plus, Undo2 } from 'lucide-react';
import { useEffect } from 'react';
import { openCompare } from '@/features/specification/actions';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { blockedBy, describe, describeDone, totalsOf, updating } from './choices';
import { DoneStep } from './DoneStep';
import styles from './ImportDialog.module.css';
import { InputStep, pickFiles } from './InputStep';
import { MigratePage } from './MigratePage';
import { PreviewStep } from './PreviewStep';
import { addFiles, applyImport, end, startOver, takeText, undoImport, useImport } from './state';

interface Props {
  close: () => void;
}

/** One door for every kind of import: put it in, preview, done. */
export function ImportDialog({ close }: Props) {
  const page = useImport((state) => state.page);
  const applying = useImport((state) => state.applying);
  useEffect(listenForPaste, []);
  const leave = () => {
    // Waits while writing, because closing now would leave the user not knowing whether it imported.
    if (applying) return;
    end();
    close();
  };
  if (page === 'preview') return <Preview leave={leave} close={close} />;
  if (page === 'done') return <Done leave={leave} />;
  if (page === 'migrate') {
    return (
      <Dialog
        title={t('Migrate from another app')}
        size="md"
        onClose={leave}
        extra={
          <Button icon={ArrowLeft} onClick={startOver}>
            {t('Back')}
          </Button>
        }
      >
        <MigratePage />
      </Dialog>
    );
  }
  return (
    <Dialog
      title={t('Import')}
      size="md"
      onClose={leave}
      extra={
        <Button
          variant="ghost"
          icon={ArrowRightLeft}
          onClick={() => useImport.setState({ page: 'migrate', problem: null })}
        >
          {t('Migrate from another app…')}
        </Button>
      }
    >
      <InputStep />
    </Dialog>
  );
}

function Preview({ leave, close }: { leave: () => void; close: () => void }) {
  const { plan, choices, applying, reading } = useImport();
  const files = plan?.files ?? [];
  const what = describe(totalsOf(files, choices));
  const blocked = blockedBy(files, choices);
  const updated = files.find((one) => updating(choices[one.id]) && one.path);
  const apply = async () => {
    // With nothing but an update there is nothing to write yet.
    if (what && !(await applyImport())) return;
    end();
    close();
    if (updated?.path) await openCompare(updating(choices[updated.id]), updated.path);
  };
  return (
    <Dialog
      title={t('Preview import')}
      size="lg"
      flush
      onClose={leave}
      onSubmit={() => void apply()}
      submitLabel={
        what
          ? t('Import {what}', { what })
          : updated
            ? t('Review the differences')
            : t('Nothing selected')
      }
      submitDisabled={(!what && !updated) || blocked !== null || reading}
      busy={applying}
      extra={
        <>
          <Button icon={ArrowLeft} disabled={applying} onClick={startOver}>
            {t('Back')}
          </Button>
          <Button icon={Plus} disabled={applying || reading} onClick={() => void pickFiles()}>
            {t('Add files')}
          </Button>
          {blocked && <span className={styles.blocked}>{blocked}</span>}
        </>
      }
    >
      <PreviewStep />
    </Dialog>
  );
}

function Done({ leave }: { leave: () => void }) {
  const finished = useImport((state) => state.finished);
  if (!finished) return null;
  const undo = async () => {
    leave();
    await undoImport(finished);
  };
  return (
    <Dialog
      title={t('Imported {what}', { what: describeDone(finished.done) })}
      size="md"
      onClose={leave}
      extra={
        <>
          <Button icon={Undo2} onClick={() => void undo()}>
            {t('Undo')}
          </Button>
          <Button variant="primary" className={styles.last} data-first-focus onClick={leave}>
            {t('Done')}
          </Button>
        </>
      }
    >
      <DoneStep notes={finished.done.notes} unlisted={finished.done.unlisted} onLeave={leave} />
    </Dialog>
  );
}

/** Paste anywhere in the box, without clicking a text field first. */
function listenForPaste(): () => void {
  const paste = (event: ClipboardEvent) => {
    const { clipboardData: data, target } = event;
    const { page } = useImport.getState();
    const element = target as Element;
    // Another small dialog, like the path prompt, is open above.
    const dialogs = document.querySelectorAll('[role="dialog"]');
    const isAbove = dialogs.length > 1 && !dialogs[0]?.contains(element);
    if (!data || isAbove || page === 'done') return;
    if (data.files.length) {
      event.preventDefault();
      void addFiles(data);
      return;
    }
    // In the variable table, pasting edits that cell.
    const isTyping = element.matches('input, textarea') && !element.matches('[data-import-text]');
    const text = data.getData('text/plain');
    if (isTyping || !text.trim()) return;
    if (page === 'input' && element.matches('[data-import-text]')) return;
    event.preventDefault();
    void takeText(text);
  };
  document.addEventListener('paste', paste);
  return () => document.removeEventListener('paste', paste);
}
