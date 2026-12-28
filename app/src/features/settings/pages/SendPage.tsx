import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { NumberField, TextField } from '@/ui/TextField';
import { FlagLine, Group, Line } from '../Line';

export function SendPage() {
  const settings = useSettings();
  return (
    <>
      <p>
        {t(
          'Applies to every request unless a collection, a folder or the request itself says otherwise.',
        )}
      </p>
      <SettingsEditor settings={settings.send} onChange={(send) => changeSettings({ send })} />
      <Group title={t('Automatic headers')}>
        <FlagLine
          of="sendNoCache"
          hint={t('Keeps servers and proxies from returning a cached copy.')}
        />
        <Line
          of="requestIdHeader"
          hint={t(
            'The header that carries this ID, so you can find a send in the server log. Leave empty to skip it.',
          )}
        >
          <TextField
            label={t('A unique ID for every send')}
            showLabel={false}
            mono
            value={settings.requestIdHeader}
            placeholder="X-Request-Id"
            onChange={(requestIdHeader) => changeSettings({ requestIdHeader })}
          />
        </Line>
      </Group>
      <Group title={t('Limits')}>
        <Line of="maxResponseMb" hint={t('Stops downloading past this size. 0 means no limit.')}>
          <NumberField
            label={t('Largest response')}
            showLabel={false}
            unit="MB"
            value={settings.maxResponseMb}
            onChange={(size) => changeSettings({ maxResponseMb: size ?? 0 })}
          />
        </Line>
        <Line
          of="scriptTimeoutMs"
          hint={t('Scripts are stopped past this time. 0 means no limit.')}
        >
          <NumberField
            label={t('Longest script run')}
            showLabel={false}
            unit="ms"
            value={settings.scriptTimeoutMs}
            onChange={(time) => changeSettings({ scriptTimeoutMs: time ?? 0 })}
          />
        </Line>
      </Group>
      <Group title={t('File')}>
        <FlagLine
          of="files.allowOutside"
          hint={t(
            "When off, a collection from someone else can't quietly send your private files.",
          )}
        />
      </Group>
      <Group title="gRPC">
        <FlagLine
          of="grpcReflection"
          hint={t(
            'After you enter a gRPC address, the app asks servers that have reflection. When off, it asks only when you click Reload.',
          )}
        />
      </Group>
    </>
  );
}
