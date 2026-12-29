import { BookmarkPlus, Download, ListChecks, type LucideIcon } from 'lucide-react';
import { whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { Parts } from '@/shell/Parts';
import { contributions, findCommand, runCommand } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { sendRequest } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { toastError } from '@/ui/toast';
import { useCleared } from './clear';
import styles from './NoResponse.module.css';
import { Waiting } from './Waiting';

/** The response pane while this request has no result to show. */
export function NoResponse({ id, isSlow }: { id: string; isSlow: boolean }) {
  const places = contributions('responsePlaceholders');
  const shown = places.map(({ useShown }) => useShown(id));
  const isCleared = useCleared((cleared) => id in cleared);
  const isUnknown = !isCleared && shown.includes(null);
  const Instead = isCleared ? null : places.find((_, index) => shown[index])?.component;
  return (
    <>
      <div className={styles.head} data-response-row="empty">
        <strong>Response</strong>
        <Parts of="responseTools" id={id} side="left" />
      </div>
      <Parts of="responseNotices" id={id} />
      {isSlow ? (
        <Waiting id={id} />
      ) : Instead ? (
        <>
          <div className={styles.also}>
            <Parts of="emptyResponses" id={id} />
          </div>
          <Safe place="responsePlaceholder" of={id}>
            <Instead key={id} id={id} />
          </Safe>
        </>
      ) : (
        !isUnknown && <Suggestions id={id} />
      )}
    </>
  );
}

interface Next {
  /** The command run on the response just received. */
  command: string;
  icon: LucideIcon;
  title: () => string;
  /** The command sends by itself before acting, so do not send first. */
  sends?: boolean;
}

const NEXT: Next[] = [
  {
    command: 'checks.fromResponse',
    icon: ListChecks,
    title: () => t('Send + Add checks from the response'),
  },
  { command: 'example.save', icon: BookmarkPlus, title: () => t('Send + Save as example') },
  {
    command: 'request.sendAndSave',
    icon: Download,
    title: () => t('Send + Save the response to a file'),
    sends: true,
  },
];

async function sendThen(id: string, command: string): Promise<void> {
  const isHere = whileHere();
  try {
    const report = await sendRequest(id);
    // The command works on the open tab, so switching tab or workspace drops it.
    if (report?.response && isHere() && activeItem() === id) runCommand(command);
  } catch (error) {
    toastError(t("Couldn't send"), error);
  }
}

function Suggestions({ id }: { id: string }) {
  return (
    <div className={`${styles.middle} ${styles.next}`}>
      <Parts of="emptyResponses" id={id} />
      {NEXT.filter(({ command }) => findCommand(command)).map(({ command, icon, title, sends }) => (
        <Button
          key={command}
          size="sm"
          variant="ghost"
          icon={icon}
          onClick={() => (sends ? runCommand(command) : void sendThen(id, command))}
        >
          {title()}
        </Button>
      ))}
    </div>
  );
}
