import { useRef, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { openScratch, useSession } from '@/state/session';
import { activeItem, openNewRequest, whenTabsReady } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { isCurl, openCurl } from './curl';
import styles from './QuickTry.module.css';
import { send } from './UrlBar';

const MOST_LINES = 6;

/** Gửi thử một địa chỉ hay lệnh cURL ngay ở màn chào, không cần tạo gì trước. */
export function QuickTry({ initial = '', onSent }: { initial?: string; onSent?: () => void }) {
  const [text, setText] = useState(initial);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    const failed = await tryNow(text.trim());
    setBusy(false);
    if (failed === null) onSent?.();
    if (!form.current?.isConnected) return;
    setProblem(failed);
    // Đã nói ngay dưới ô vừa gõ thì màn chào không phải nói lại lần nữa.
    if (failed) useSession.setState({ problem: null });
  };
  return (
    <form
      ref={form}
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <textarea
        // biome-ignore lint/a11y/noAutofocus: việc đầu tiên người mới mở app muốn làm
        autoFocus
        data-first-focus
        className={styles.text}
        rows={Math.min(MOST_LINES, text.split('\n').length)}
        value={text}
        aria-label={t('Dán địa chỉ hoặc lệnh curl')}
        aria-invalid={Boolean(problem)}
        placeholder={t('Dán địa chỉ hoặc lệnh curl')}
        spellCheck={false}
        onChange={(event) => {
          setText(event.target.value);
          setProblem(null);
        }}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          void submit();
        }}
      />
      <Button type="submit" variant="primary" busy={busy}>
        {t('Gửi thử§địa chỉ')}
      </Button>
      {problem && (
        <p role="alert" className={styles.problem}>
          {problem}
        </p>
      )}
    </form>
  );
}

/**
 * Mở thứ vừa dán trong workspace đang mở, chưa mở cái nào thì trong khu nháp, rồi gửi ngay. Trả về vì
 * sao chưa làm được, khi đó không mở gì; chuỗi trống là người dùng đã bỏ giữa chừng.
 */
async function tryNow(text: string): Promise<string | null> {
  let read = null;
  if (isCurl(text)) {
    try {
      read = await call('curl.parse', { text });
    } catch (error) {
      return errorMessage(error);
    }
  }
  if (useSession.getState().phase !== 'open' && !(await openScratch())) {
    return useSession.getState().problem ?? '';
  }
  await whenTabsReady();
  if (read) {
    await openCurl(read.requests, read.notes, text);
    // Nhiều lệnh thì chỉ mở ra, người dùng chọn lệnh nào gửi.
    const id = activeItem();
    if (id && read.requests.length === 1) void send(id);
  } else {
    const id = openNewRequest(text ? { url: text } : {});
    if (text) void send(id);
  }
  return null;
}
