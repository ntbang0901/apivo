import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Select } from '@/ui/Select';
import { titleOf } from '../catalog';
import { FlagLine, Group, Line } from '../Line';

export function ResponsePage() {
  const response = useSettings((state) => state.response);
  return (
    <>
      <Group title={t('Content')}>
        <Line
          of="response.jsonFirst"
          hint={t('You can override it per request with the content type button above the body.')}
        >
          <Select
            label={titleOf('response.jsonFirst')}
            value={response.jsonFirst}
            options={[
              {
                value: false,
                label: t('From the header'),
                description: t(
                  'If the header is missing or clearly wrong, the app looks at the content.',
                ),
              },
              {
                value: true,
                label: t('Try JSON first'),
                description: t(
                  'Anything that parses as JSON is shown as JSON, whatever the server says.',
                ),
              },
            ]}
            onChange={(jsonFirst) => changeSettings({ response: { ...response, jsonFirst } })}
          />
        </Line>
      </Group>
      <Group title={t('Links')}>
        <FlagLine
          of="response.keepLinkHeaders"
          hint={t(
            'Copies the request headers and authorization to the new request, only when the link points to the same server. Links to other servers never carry them, because they may contain secrets.',
          )}
        />
      </Group>
    </>
  );
}
