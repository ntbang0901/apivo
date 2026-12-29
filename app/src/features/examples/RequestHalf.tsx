import { FieldTable } from '@/editor/FieldTable';
import { PlaceWithin } from '@/editor/place';
import { VariableField } from '@/editor/VariableField';
import type { BodyDoc, ExampleRequest, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { editExample, type OwnedExample } from '@/state/examples';
import { useParent } from '@/state/inherited';
import { useSection } from '@/state/sections';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { SectionTabs } from '@/ui/SectionTabs';
import { Select } from '@/ui/Select';
import { BodyContent, formatKindOf } from '../parts/body/BodyContent';
import { bodyKinds, hasBody } from '../parts/body/kinds';
import { FormatButton } from '../parts/formatting/FormatButton';
import { HeadersEditor } from '../parts/HeadersEditor';
import { MethodMenu } from '../parts/MethodMenu';
import { readUrl, showUrl } from '../parts/url';
import styles from './ExampleTab.module.css';
import { requestPart } from './work';

const NONE: never[] = [];
export const REQUEST_SECTIONS = 'example request';

const edit = (id: string, change: (request: ExampleRequest) => Partial<ExampleRequest>) =>
  editExample(id, ({ request }) =>
    request ? { request: { ...request, ...change(request) } } : {},
  );

/** The method and address recorded in the example. */
export function Address({ owned: { request: owner, example } }: { owned: OwnedExample }) {
  const variables = useVariables(useParent(owner));
  const { id, request } = example;
  if (!request) return null;
  return (
    <PlaceWithin at="/request">
      <div className={styles.address}>
        <MethodMenu method={request.method} onChange={(method) => edit(id, () => ({ method }))} />
        <VariableField
          plain
          size="lg"
          label={t('URL in the example')}
          place="/url"
          placeholder={t('No URL recorded')}
          value={showUrl(request)}
          onChange={(text) => edit(id, (now) => readUrl(text, now))}
          variables={variables}
          className={styles.url}
        />
      </div>
    </PlaceWithin>
  );
}

const enabled = (rows: { enabled: boolean }[]) => rows.filter((row) => row.enabled).length;

/** The request half of the example. */
export function RequestHalf({ owned: { request: owner, example } }: { owned: OwnedExample }) {
  const { id, request } = example;
  const variables = useVariables(useParent(owner));
  const [section, choose] = useSection(REQUEST_SECTIONS, id, 'params');
  if (!request) return <Missing owner={owner} id={id} />;
  const change = (some: Partial<ExampleRequest>) => edit(id, () => some);
  return (
    <PlaceWithin at="/request">
      <div className={styles.half}>
        <SectionTabs
          label={t('Sections of the request in the example')}
          value={section}
          onChange={choose}
          sections={[
            {
              id: 'params',
              label: t('Params'),
              count: enabled(request.params) + request.pathParams.length,
            },
            { id: 'headers', label: t('Headers'), count: enabled(request.headers) },
            { id: 'body', label: t('Body'), marked: hasBody(request.body) },
          ]}
        />
        <div className={styles.content}>
          {section === 'params' && (
            <div className={styles.page}>
              <FieldTable
                label={t('Params')}
                place="/params"
                rows={request.params}
                onChange={(params) => change({ params })}
                variables={variables}
              />
              {request.pathParams.length > 0 && (
                <FieldTable
                  fixed
                  label={t('Path variables')}
                  place="/pathParams"
                  rows={request.pathParams}
                  onChange={(pathParams) => change({ pathParams })}
                  variables={variables}
                />
              )}
            </div>
          )}
          {section === 'headers' && (
            <div className={styles.page}>
              <HeadersEditor
                rows={request.headers}
                onChange={(headers) => change({ headers })}
                variables={variables}
                inherited={NONE}
              />
            </div>
          )}
          {section === 'body' && (
            <Body
              id={id}
              body={request.body}
              variables={variables}
              change={(some) => edit(id, ({ body }) => ({ body: { ...body, ...some } }))}
            />
          )}
        </div>
      </div>
    </PlaceWithin>
  );
}

interface BodyProps {
  id: string;
  body: BodyDoc;
  change: (some: Partial<BodyDoc>) => void;
  variables: VisibleVariable[];
}

function Body({ id, body, change, variables }: BodyProps) {
  // The response pane also has a format button, so the two need different names.
  const composer = `${id} request`;
  return (
    <>
      <div className={styles.bar}>
        <Select
          size="sm"
          label={t('Body type')}
          value={body.type}
          options={bodyKinds()}
          onChange={(type) => change({ type })}
        />
        {formatKindOf(body) && body.text.trim() && <FormatButton id={composer} />}
      </div>
      <BodyContent id={composer} body={body} change={change} variables={variables} />
    </>
  );
}

/** Examples imported from elsewhere sometimes only have a response. */
function Missing({ owner, id }: { owner: string; id: string }) {
  const copy = () => {
    const doc = docOf(owner)?.doc;
    if (doc?.kind === 'request') editExample(id, { request: requestPart(doc) });
  };
  return (
    <EmptyState
      title={t('This example only records a response')}
      actions={<Button onClick={copy}>{t('Copy from the current request')}</Button>}
    />
  );
}
