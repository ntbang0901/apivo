import { ArrowLeft, ArrowRightLeft, Plus, Undo2 } from 'lucide-react';
import { useEffect } from 'react';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { blockedBy, describe, describeDone, totalsOf } from './choices';
import { DoneStep } from './DoneStep';
import styles from './ImportDialog.module.css';
import { InputStep, pickFiles } from './InputStep';
import { MigratePage } from './MigratePage';
import { PreviewStep } from './PreviewStep';
import { addFiles, addSources, applyImport, end, startOver, undoImport, useImport } from './state';

interface Props {
  close: () => void;
}

/** Một cửa cho mọi kiểu nhập: đưa vào, xem trước, rồi xong. */
export function ImportDialog({ close }: Props) {
  const page = useImport((state) => state.page);
  const applying = useImport((state) => state.applying);
  useEffect(listenForPaste, []);
  const leave = () => {
    // Đang ghi thì đợi, vì đóng lúc này người dùng không biết đã nhập hay chưa.
    if (applying) return;
    end();
    close();
  };
  if (page === 'preview') return <Preview leave={leave} close={close} />;
  if (page === 'done') return <Done leave={leave} />;
  if (page === 'migrate') {
    return (
      <Dialog
        title={t('Chuyển từ app khác')}
        size="md"
        onClose={leave}
        extra={
          <Button icon={ArrowLeft} onClick={startOver}>
            {t('Quay lại')}
          </Button>
        }
      >
        <MigratePage />
      </Dialog>
    );
  }
  return (
    <Dialog
      title={t('Nhập')}
      size="md"
      onClose={leave}
      extra={
        <Button
          variant="ghost"
          icon={ArrowRightLeft}
          onClick={() => useImport.setState({ page: 'migrate', problem: null })}
        >
          {t('Chuyển từ app khác…')}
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
  const apply = async () => {
    if (!(await applyImport())) return;
    end();
    close();
  };
  return (
    <Dialog
      title={t('Xem trước khi nhập')}
      size="lg"
      flush
      onClose={leave}
      onSubmit={() => void apply()}
      submitLabel={what ? t('Nhập {what}', { what }) : t('Chưa chọn gì để nhập')}
      submitDisabled={!what || blocked !== null || reading}
      busy={applying}
      extra={
        <>
          <Button icon={ArrowLeft} disabled={applying} onClick={startOver}>
            {t('Quay lại')}
          </Button>
          <Button icon={Plus} disabled={applying || reading} onClick={() => void pickFiles()}>
            {t('Thêm file')}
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
      title={t('Đã nhập {what}', { what: describeDone(finished.done) })}
      size="md"
      onClose={leave}
      extra={
        <>
          <Button icon={Undo2} onClick={() => void undo()}>
            {t('Hoàn tác')}
          </Button>
          <Button variant="primary" className={styles.last} data-first-focus onClick={leave}>
            {t('Xong')}
          </Button>
        </>
      }
    >
      <DoneStep notes={finished.done.notes} unlisted={finished.done.unlisted} onLeave={leave} />
    </Dialog>
  );
}

/** Dán ở bất cứ đâu trong hộp, không cần bấm vào ô chữ trước. */
function listenForPaste(): () => void {
  const paste = (event: ClipboardEvent) => {
    const { clipboardData: data, target } = event;
    const { page } = useImport.getState();
    const element = target as Element;
    // Một hộp nhỏ khác, như hộp hỏi đường dẫn, đang mở phía trên.
    const dialogs = document.querySelectorAll('[role="dialog"]');
    const isAbove = dialogs.length > 1 && !dialogs[0]?.contains(element);
    if (!data || isAbove || page === 'done') return;
    if (data.files.length) {
      event.preventDefault();
      void addFiles(data);
      return;
    }
    // Trong bảng biến thì dán là sửa ô đó.
    const isTyping = element.matches('input, textarea') && !element.matches('[data-import-text]');
    const text = data.getData('text/plain');
    if (isTyping || !text.trim()) return;
    if (page === 'input' && element.matches('[data-import-text]')) return;
    event.preventDefault();
    if (page !== 'preview') useImport.setState({ text });
    void addSources([{ type: 'text', text }]);
  };
  document.addEventListener('paste', paste);
  return () => document.removeEventListener('paste', paste);
}
