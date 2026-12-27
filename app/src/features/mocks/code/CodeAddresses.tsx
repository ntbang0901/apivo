import { Copy, FileCode2, Plus, Send } from 'lucide-react';
import type { MockDoc, MockEndpoints } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { MethodLabel } from '@/ui/Labels';
import { EmptyState } from '@/ui/Notice';
import styles from '../editor/Addresses.module.css';
import { copyUrl, showCode, trySend } from '../state';
import { codeOf, scenarioFile, withEndpoint, writeCode } from './files';

interface Props {
  id: string;
  doc: MockDoc;
  url: string;
  found: MockEndpoints | null;
}

/** Địa chỉ khai bằng `// @endpoint` trong code. */
export function CodeAddresses({ id, doc, url, found }: Props) {
  if (!found) return null;
  const main = doc.scenarios.find((one) => one.default) ?? doc.scenarios[0];
  const declare = () => {
    if (!main) return;
    const file = scenarioFile(main.name);
    const { code, line } = withEndpoint(codeOf(doc, file) ?? '');
    writeCode(id, file, code);
    showCode(id, file, line);
  };
  if (!found.code.length) {
    return (
      <EmptyState
        icon={FileCode2}
        title={t('Code chưa khai địa chỉ nào')}
        actions={
          <Button icon={Plus} onClick={declare}>
            {t('Chèn dòng khai địa chỉ')}
          </Button>
        }
      >
        {t(
          'Mock vẫn trả lời theo code. Thêm một dòng {example} phía trên mỗi địa chỉ để thấy chúng ở đây và gọi thử.',
          { example: '// @endpoint GET /don/:id' },
        )}
      </EmptyState>
    );
  }
  return (
    <ul className={styles.list} aria-label={t('Địa chỉ mock trả lời')}>
      {found.code.map((one) => {
        const address = `${one.method} ${one.path}`;
        return (
          <li key={`${one.file}:${one.line}`} className={styles.declared}>
            <MethodLabel method={one.method} />
            <button
              type="button"
              className={styles.path}
              title={t('Mở {file} ở dòng {line}', { file: one.file, line: one.line })}
              onClick={() => showCode(id, one.file, one.line)}
            >
              <code>{one.path}</code>
              <span className={styles.name}>
                {one.file}:{one.line}
              </span>
            </button>
            <IconButton
              label={t('Gọi thử {address}', { address })}
              icon={Send}
              size="sm"
              onClick={() => void trySend(id, one.method, one.path)}
            />
            <IconButton
              label={t('Chép URL của {name}', { name: address })}
              icon={Copy}
              size="sm"
              onClick={() => void copyUrl(`${url}${one.path}`)}
            />
          </li>
        );
      })}
    </ul>
  );
}
