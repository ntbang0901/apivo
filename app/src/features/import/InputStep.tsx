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
import { addSources, readRepo, takeText, useImport } from './state';

/** Chờ người dùng ngừng gõ rồi mới đọc. Dán thì đọc ngay. */
const TYPING_DELAY = 600;

export async function pickFiles(): Promise<void> {
  const paths = await platform.pickFiles({ title: t('Chọn file để nhập'), many: true });
  await addSources(paths.map((path) => ({ type: 'path', path })));
}

export async function pickFolder(): Promise<void> {
  const path = await platform.pickFolder({ title: t('Chọn thư mục để nhập') });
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
  // Đọc cả một thư mục hay tải từ mạng thì chờ người dùng bảo, vì chữ gõ dở vẫn là một đường dẫn hợp lệ.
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
    useImport.setState({ text: value, picked: {}, probed: null, problem: null });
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
            ? t('Kéo file hoặc thư mục vào đây để nhập vào “{name}”', { name: target })
            : t('Kéo file hoặc thư mục vào đây')}
        </div>
        <div className={styles.buttons}>
          <Button icon={File} onClick={() => void pickFiles()}>
            {t('Chọn file')}
          </Button>
          <Button icon={FolderOpen} onClick={() => void pickFolder()}>
            {t('Chọn thư mục')}
          </Button>
        </div>
      </div>
      <label className={styles.paste}>
        <span className={styles.label}>
          {takesCurl
            ? t('Hoặc dán lệnh cURL, nội dung file, địa chỉ web hay địa chỉ repo Git')
            : t('Hoặc dán nội dung file, địa chỉ web hay địa chỉ repo Git')}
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
              ? t('Đây là một đường dẫn trên máy này. App sẽ đọc những gì ở đó để xem trước.')
              : t('Đây là một địa chỉ. App sẽ tải nội dung ở đó về để xem trước.')}
          </span>
          <Button
            size="sm"
            shortcut="Enter"
            onClick={() => (address ? void takeText(text) : read(text))}
          >
            {isPath(text) ? t('Đọc') : t('Tải về')}
          </Button>
        </div>
      ) : (
        names.length > 0 && (
          <p className={styles.formats}>{t('Đọc được: {names}', { names: names.join(', ') })}</p>
        )
      )}
    </div>
  );
}
