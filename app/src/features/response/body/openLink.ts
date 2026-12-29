import type { Field, RequestDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { blankField } from '@/state/blank';
import { docOf } from '@/state/docs';
import { inheritedHeaders } from '@/state/inherited';
import { requestOf, useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { openNewRequest } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { NO_AUTH } from '../../parts/authKinds';
import { readUrl } from '../../parts/url';

const originOf = (url: string | undefined): string | null => {
  try {
    return new URL(url ?? '').origin;
  } catch {
    return null;
  }
};

/**
 * Opens a link in the response shown as `key` as a new GET request, same collection. A link to another server
 * gets no headers or authorization, not even the collection's.
 */
export async function openLink(key: string, link: string): Promise<void> {
  const id = requestOf(key);
  try {
    const parent = nodeOf(id)?.parent ?? docOf(id)?.parent ?? null;
    const sent = useSends.getState().reports[key]?.hops[0]?.url;
    const isSameServer = originOf(link) === originOf(sent);
    const address = readUrl(link, { url: '', params: [], pathParams: [] });
    if (isSameServer) {
      openNewRequest({ ...address, name: nameOf(link), ...keptFrom(id) }, parent);
      return;
    }
    const levels = parent ? await call('item.lineage', { id: parent }) : [];
    const blocked = inheritedHeaders(levels, []).map(({ value }) => off(value));
    openNewRequest(
      { ...address, name: nameOf(link), headers: blocked, auth: { type: NO_AUTH } },
      parent,
    );
    const hasSomething = blocked.length > 0 || levels.some(({ auth }) => auth !== null);
    if (hasSomething) {
      toast(t('This link points to another server'), {
        description: t(
          'The collection headers and authorization are turned off in the new request.',
        ),
      });
    }
  } catch (error) {
    toastError(t("Couldn't open the link"), error);
  }
}

/** The old request's headers and authorization, if the user wants to keep them. `{{…}}` variables stay. */
function keptFrom(id: string): Partial<RequestDoc> {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'request' || !useSettings.getState().response.keepLinkHeaders) return {};
  return { headers: doc.headers.filter(({ enabled }) => enabled), auth: doc.auth };
}

/** A disabled row of the same name would block the parent's header. */
const off = ({ name, value }: Field): Field => blankField({ name, value, enabled: false });

function nameOf(link: string): string {
  const { host, pathname } = new URL(link);
  return pathname.length > 1 ? decodeOr(pathname) : host;
}

function decodeOr(path: string): string {
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
}
