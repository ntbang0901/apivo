import { Copy } from 'lucide-react';
import type { MockDoc, MockEndpoints } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { save } from '@/shell/saving';
import { editDoc, useDocs } from '@/state/docs';
import { GLOBALS, isInside, nameOf, nodeOf, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { copyUrl, useRunningMock } from '../state';

interface Props {
  id: string;
  doc: MockDoc;
  found: MockEndpoints | null;
}

/** Những điều cần biết về mock đang mở, đứng trên mọi mục của nó. */
export function Banners({ id, doc, found }: Props) {
  const running = useRunningMock(id);
  const collections = useTree((state) => state.collections);
  const nodes = useTree((state) => state.nodes);
  const unsaved = useUnsaved(id, doc);
  const useRunningPort = () => {
    if (!running) return;
    editDoc<'mock'>(id, { port: running.port });
    void save(id);
  };
  const saveAll = async () => {
    for (const one of unsaved) if ((await save(one)) === null) return;
  };
  const others = unsaved.filter((one) => one !== id).map((one) => nodeOf(one));
  const names = others.map((node) => (node ? `"${nameOf(node)}"` : '')).filter(Boolean);
  return (
    <>
      {running && unsaved.length > 0 && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void saveAll()}>
              {t('Lưu')}
            </Button>
          }
        >
          {names.length
            ? t('{names} có thay đổi chưa lưu, mock vẫn đang dùng bản đã lưu.', {
                names: names.length > 3 ? `${names.slice(0, 3).join(', ')}, …` : names.join(', '),
              })
            : t('Có thay đổi chưa lưu, mock vẫn đang dùng bản đã lưu.')}
        </Banner>
      )}
      {running?.run === null && (
        <Banner kind="info">
          {t(
            'Mock này do một chương trình khác trên máy chạy, ví dụ lệnh s1post mock run. Kịch bản đang dùng và số lần gọi xem ở đó.',
          )}
        </Banner>
      )}
      {running?.busy && (
        <Banner
          kind="warn"
          actions={
            doc.port !== running.port && (
              <Button size="sm" onClick={useRunningPort}>
                {t('Đổi cổng của mock thành {port}', { port: String(running.port) })}
              </Button>
            )
          }
        >
          {running.busy.holder
            ? t('Cổng {port} đang bị {holder} dùng nên mock chạy ở {actual}', {
                port: String(running.busy.port),
                holder: running.busy.holder,
                actual: String(running.port),
              })
            : t('Cổng {port} đang bận nên mock chạy ở {actual}', {
                port: String(running.busy.port),
                actual: String(running.port),
              })}
        </Banner>
      )}
      {running?.lanUrl && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" icon={Copy} onClick={() => void copyUrl(running.lanUrl ?? '')}>
              {t('Chép')}
            </Button>
          }
        >
          {t('Ai trong mạng này cũng gọi được mock, ở {url}', { url: running.lanUrl })}
        </Banner>
      )}
      {found?.problem && (
        <Banner
          kind="error"
          actions={
            <Select
              size="sm"
              label={t('Chọn collection khác')}
              value={doc.collection ?? ''}
              display={t('Chọn collection khác')}
              options={collections.map((one) => ({ value: one, label: namedOr(nodes[one]?.name) }))}
              onChange={(collection) => {
                editDoc<'mock'>(id, { collection });
                void save(id);
              }}
            />
          }
        >
          {sentence(found.problem)}
        </Banner>
      )}
      {found?.warnings.map((warning) => (
        <Banner key={warning} kind="warn">
          {warning}
        </Banner>
      ))}
    </>
  );
}

/** Mock đọc từ file, nên mọi bản đang sửa dở mà nó dùng tới đều chưa có tác dụng. */
function useUnsaved(id: string, { collection, environment }: MockDoc): string[] {
  const docs = useDocs((state) => state.docs);
  return Object.values(docs)
    .filter(({ dirty, saved }) => dirty && saved)
    .map((open) => open.id)
    .filter(
      (one) =>
        [id, environment, GLOBALS].includes(one) || (collection && isInside(one, collection)),
    );
}
