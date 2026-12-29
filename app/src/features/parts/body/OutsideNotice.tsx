import type { BodyDoc } from '@/engine/api';
import { t } from '@/i18n';
import { changeSettings, useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { fileName, isOutside } from './files';
import { useRoot } from './pick';

function filesOf(body: BodyDoc): string[] {
  if (body.type === 'file') return [body.file];
  if (body.type !== 'multipart') return [];
  return body.parts.flatMap(({ enabled, type, files }) =>
    enabled && type === 'file' ? files : [],
  );
}

/** Warns before sending, rather than letting the user hit an error and then hunt for the setting. */
export function OutsideNotice({ body }: { body: BodyDoc }) {
  const root = useRoot();
  const allowed = useSettings((settings) => settings.files.allowOutside);
  const outside = filesOf(body).filter((file) => isOutside(file, root));
  if (allowed || !outside.length) return null;
  return (
    <Banner
      kind="warn"
      actions={
        <Button size="sm" onClick={() => changeSettings({ files: { allowOutside: true } })}>
          {t('Allow')}
        </Button>
      }
    >
      {t(
        "{files} is outside the workspace folder. The app isn't allowed to read outside files yet, so that someone else's collection can't send your private files.",
        { files: outside.map(fileName).join(', ') },
      )}
    </Banner>
  );
}
