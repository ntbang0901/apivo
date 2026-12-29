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

/** Things to know about the open mock, above all its sections. */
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
              {t('Save')}
            </Button>
          }
        >
          {names.length
            ? t('Unsaved changes in {names}; the mock still uses the saved version.', {
                names: names.length > 3 ? `${names.slice(0, 3).join(', ')}, …` : names.join(', '),
              })
            : t('There are unsaved changes, the mock is still using the saved version.')}
        </Banner>
      )}
      {running?.run === null && (
        <Banner kind="info">
          {t(
            'Another program on this machine is running this mock, such as {cli} mock run. See the active scenario and call counts there.',
          )}
        </Banner>
      )}
      {running?.busy && (
        <Banner
          kind="warn"
          actions={
            doc.port !== running.port && (
              <Button size="sm" onClick={useRunningPort}>
                {t('Change the mock port to {port}', { port: String(running.port) })}
              </Button>
            )
          }
        >
          {running.busy.holder
            ? t('Port {port} is used by {holder}, so the mock runs on {actual}', {
                port: String(running.busy.port),
                holder: running.busy.holder,
                actual: String(running.port),
              })
            : t('Port {port} is busy, so the mock runs on {actual}', {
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
              {t('Copy')}
            </Button>
          }
        >
          {t('Anyone on this network can call the mock at {url}', { url: running.lanUrl })}
        </Banner>
      )}
      {found?.problem && (
        <Banner
          kind="error"
          actions={
            <Select
              size="sm"
              label={t('Choose another collection')}
              value={doc.collection ?? ''}
              display={t('Choose another collection')}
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
          {sentence(warning)}
        </Banner>
      ))}
    </>
  );
}

/** A mock reads from files, so unsaved edits it depends on have no effect yet. */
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
