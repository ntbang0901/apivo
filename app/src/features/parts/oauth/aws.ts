import type { AuthDoc } from '@/engine/api';
import { t } from '@/i18n';
import type { AuthKind } from '../authTypes';

/** Keys taken from `~/.aws`. An empty name still counts, meaning the default profile. */
export const isFromProfile = (auth: AuthDoc): boolean =>
  auth.type === 'awsv4' && auth.profile !== undefined && auth.profile !== null;
const isTyped = (auth: AuthDoc) => !isFromProfile(auth);

export const awsv4: AuthKind = {
  type: 'awsv4',
  name: () => 'AWS Signature',
  about: () => t('Signs the request the AWS way, version 4.'),
  params: [
    { key: 'profile', label: () => 'Profile', placeholder: 'default', shown: isFromProfile },
    { key: 'accessKey', label: () => 'Access key', shown: isTyped },
    { key: 'secretKey', label: () => 'Secret key', kind: 'secret', shown: isTyped },
    { key: 'region', label: () => t('Region'), placeholder: 'us-east-1' },
    { key: 'service', label: () => t('Service'), placeholder: 'execute-api' },
    { key: 'sessionToken', label: () => 'Session token', kind: 'secret', shown: isTyped },
    {
      key: 'addAuthDataToQuery',
      label: () => t('Put the signature in the URL instead of a header'),
      kind: 'flag',
      advanced: true,
    },
  ],
};
