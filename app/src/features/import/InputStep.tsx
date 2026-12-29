import { File, FolderInput, FolderOpen } from 'lucide-react';
import { type ChangeEvent, useEffect, useRef } from 'react';
import { call } from '@/engine/client';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import styles from './InputStep.module.css';
import { Problem } from './Problem';
import { Reading } from './Reading';
import { RepoFields } from './RepoFields';
import { isAddress, isPath } from './sources';
import { addSources, changeText, readRepo, takeText, useImport } from './state';

/** Waits for typing to pause before reading. A paste is read at once. */
const TYPING_DELAY = 600;

export async function pickFiles(): Promise<void> {
  const paths = await platform.pickFiles({ title: t('Choose files to import'), many: true });
  await addSources(paths.map((path) => ({ type: 'path', path })));
}

export async function pickFolder(): Promise<void> {
  const path = await platform.pickFolder({ title: t('Choose a folder to import') });
  if (path) await addSources([{ type: 'path', path }]);
}

/** A repository found by asking git has no branch or folder written in its address. */
const ANY_BRANCH = { branch: '', folder: '' };

export function InputStep() {
  const { text, reading, problem, formats, place } = useImport();
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const names = [...new Set(formats.map(({ name }) => name))];
  const target = nodeOf(place)?.name;
  // Reading a whole folder or downloading from the network waits to be asked, since a half-typed path is
  // still a valid path.
  const waits = isAddress(text) || isPath(text);
  const takesCurl = formats.some(({ id }) => id === 'curl');
  const address = isAddress(text) ? text.trim() : null;
  const written = useLoaded(address, () => call('import.address', { text: address ?? '' }));
  const probed = useImport((state) => state.probed);
  const repo = written.value ?? (address && probed === address ? ANY_BRANCH : null);

  const read = (value: string) => {
    clearTimeout(timer.current);
    if (value.trim()) void addSources([{ type: 'text', text: value }]);
  };
  const type = (event: ChangeEvent<HTMLTextAreaElement>) => {
    const { value } = event.target;
    const { inputType } = event.nativeEvent as InputEvent;
    changeText(value);
    clearTimeout(timer.current);
    if (inputType === 'insertFromPaste' || inputType === 'insertFromDrop') {
      if (value.trim()) void takeText(value);
      return;
    }
    if (!isAddress(value) && !isPath(value))
      timer.current = setTimeout(() => read(value), TYPING_DELAY);
  };

  return (
    <div className={styles.step}>
      <div className={styles.zone}>
        <FolderInput size={28} strokeWidth={1.5} aria-hidden className={styles.picture} />
        <div className={styles.lead}>
          {target
            ? t('Drop files or folders here to import into “{name}”', { name: target })
            : t('Drop files or folders here')}
        </div>
        <div className={styles.buttons}>
          <Button icon={File} onClick={() => void pickFiles()}>
            {t('Choose files')}
          </Button>
          <Button icon={FolderOpen} onClick={() => void pickFolder()}>
            {t('Choose a folder')}
          </Button>
        </div>
      </div>
      <label className={styles.paste}>
        <span className={styles.label}>
          {takesCurl
            ? t('Or paste a cURL command, file content, a URL or a Git repository URL')
            : t('Or paste file content, a URL or a Git repository URL')}
        </span>
        <textarea
          data-import-text
          data-first-focus
          className={styles.text}
          rows={4}
          value={text}
          spellCheck={false}
          autoComplete="off"
          placeholder={'{ "info": … }\nhttps://…'}
          onChange={type}
          onKeyDown={(event) => {
            if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
            const wants = event.metaKey || event.ctrlKey || waits;
            if (!wants || event.shiftKey) return;
            event.preventDefault();
            if (repo) void readRepo();
            else if (address) void takeText(text);
            else read(text);
          }}
        />
      </label>
      {repo && !reading && <RepoFields address={address ?? ''} found={repo} />}
      {reading ? (
        <Reading />
      ) : problem ? (
        <Problem problem={problem} />
      ) : repo ? null : waits ? (
        <div className={styles.address}>
          <span>
            {isPath(text)
              ? t(
                  'This is a path on this machine. The app will read what is there so you can preview it.',
                )
              : t('This is a URL. The app will download its content for a preview.')}
          </span>
          <Button
            size="sm"
            shortcut="Enter"
            onClick={() => (address ? void takeText(text) : read(text))}
          >
            {isPath(text) ? t('Read') : t('Download')}
          </Button>
        </div>
      ) : (
        names.length > 0 && (
          <p className={styles.formats}>{t('Reads: {names}', { names: names.join(', ') })}</p>
        )
      )}
    </div>
  );
}
