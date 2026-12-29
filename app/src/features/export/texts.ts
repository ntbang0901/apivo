import type { ExportPlan, OmissionNote, PlainSecret } from '@/engine/api';
import { variableNames } from '@/features/parts/leftBehind';
import { t } from '@/i18n';
import { nameOf } from '@/state/tree';

/**
 * The path to an item. Global variables have no name of their own, so they are called as elsewhere in the
 * app.
 */
export const placeName = ({ item, name }: { item: string; name: string }) =>
  nameOf({ id: item, name });

export const secretCount = ({ secrets }: ExportPlan): number =>
  secrets.reduce((sum, { variables }) => sum + variables.length, 0);

/** Nobody reads more than this, and it pushes other parts off screen. */
const NAMED = 12;

/**
 * Names of secret variables. From two places up, include the place, since every environment has a `token`.
 */
export function secretNames(plan: ExportPlan): string {
  let left = NAMED;
  const shown = [];
  for (const place of plan.secrets) {
    const variables = place.variables.slice(0, left);
    left -= variables.length;
    if (variables.length) shown.push({ name: placeName(place), variables });
  }
  const names =
    plan.secrets.length > 1 ? variableNames(shown) : (shown[0]?.variables.join(', ') ?? '');
  const more = secretCount(plan) - (NAMED - left);
  return more > 0 ? t('{names} and {count} more', { names, count: more }) : names;
}

/** Why something did not go into the file, by the code the engine gives. */
export function noteText(note: OmissionNote): string {
  switch (note.code) {
    case 'itemNotWritten':
      return t("this is a {kind} item, which this format can't hold, so it is left out", {
        kind: note.kind,
      });
    case 'broken':
      return t('A file with errors is left out of the export: {path} ({why})', {
        path: note.path,
        why: note.why,
      });
    case 'inheritsFrom':
      return t(
        'Takes variables from “{base}”: the file holds all of them, but later changes to “{base}” do not reach it',
        { base: note.base },
      );
    case 'environmentLook':
      return t('The color and the production environment mark are not exported');
    case 'environmentDescription':
      return t('The environment description is not exported');
    case 'status':
      return t('The status “{status}” is not exported', { status: note.status });
    case 'savedRuns':
      return t('Run configurations are not exported: {names}', { names: note.names });
    case 'attachedEnvironments':
      return t(
        'The list of linked environments is not exported, so pick the environment yourself in the other app',
      );
    case 'sharedHeaders':
      return t(
        'Headers set here are written into each request inside, because Postman has no shared place for them',
      );
    case 'ownProxy':
      return t('The proxy set here is not exported, so set it again in the other app');
    case 'headerPresets':
      return t('Header presets are not exported: {names}', { names: note.names });
    case 'tags':
      return t('Tags are not exported: {names}', { names: note.names });
    case 'unknownKeys':
      return t('Keys you added to the file by hand are not exported: {names}', {
        names: note.names,
      });
    case 'ownSyntax':
      return t('Only {app} understands {names}. Other apps send it as written', {
        names: note.names,
      });
    case 'vaultInText':
      return t(
        "Postman can't read the {app} vault. You get an empty secret variable named “vault-…” for each of these, fill in the values: {names}",
        { names: note.names },
      );
    case 'vaultPointers':
      return t(
        'Variables that point into the {app} vault are left empty. Fill in their values: {names}',
        {
          names: note.names,
        },
      );
    case 'link':
      return t('The link to the original request is not exported. The file holds the full request');
    case 'linkOutside':
      return t(
        'The link is not exported because the original request is not in the file. The file holds the full request',
      );
    case 'savedBodies':
      return t(
        'Only the selected body is exported; {count} other saved {count:body is|bodies are} left out',
        {
          count: note.count,
        },
      );
    case 'baseline':
      return t(
        'Postman has no comparison baseline, so the baseline example becomes an ordinary one',
      );
    case 'oldUrlRules':
      return t(
        "Postman files can't record legacy URL encoding, so Postman sends the request with standard encoding",
      );
    case 'attachment':
      return t(
        'Only the path “{path}” of the attached file is written. Its content is not in the export',
        {
          path: note.path,
        },
      );
    case 'authNotWritten':
      return t(
        "The “{kind}” auth type can't be written to a .http file, so the request is written without it",
        { kind: note.kind },
      );
    case 'awsNeedsVsCode':
      return t('Only the VS Code REST Client can sign AWS auth');
    case 'restClientSkipsEnvFiles':
      return t(
        'VS Code REST Client does not read http-client.env.json. To send with it, copy the variables from here into the rest-client.environmentVariables setting',
      );
    case 'requestScripts':
      return t("Scripts can't run in a .http file, they are only written as comments");
    case 'sharedScripts':
      return t('Shared scripts here are not written to the .http file');
    case 'requestChecks':
      return t("Checks can't run in a .http file, they are only written as comments");
    case 'sharedChecks':
      return t('Shared checks here are not written to the .http file');
    case 'readerMayNotKnow':
      return t('A .http file reader may not understand {names}', { names: note.names });
    case 'examplesNotWritten':
      return t('Saved examples are not written to the .http file');
    case 'bodyMarks':
      return t(
        'The body has lines starting with ###, “< ” or “> ”, which a .http file reader takes to mean something else',
      );
    case 'binaryPart':
      return t(
        "The file “{name}” kept inside the request can't be written into a .http file. Put it next to the .http file",
        { name: note.name },
      );
    case 'loginOutside':
      return t(
        'The login request used by the auth here is not in the file. Choose one again after importing into another workspace',
      );
    case 'environmentsOutside':
      return t(
        'An environment this collection refers to is not in the file. Choose one again after importing into another workspace',
      );
    case 'protoFiles':
      return t('gRPC definition files are not in the exported file, copy them yourself: {names}', {
        names: note.names,
      });
    case 'postmanAuth':
      return authText(note.kind);
  }
}

function authText(kind: string): string {
  if (kind === 'loginRequest') {
    return t(
      "Postman can't take a token from a login request. Use a pre-request script or an OAuth 2.0 type instead. The file says there is no auth",
    );
  }
  if (kind === 'awsv4') {
    return t(
      "Postman can't read keys from an AWS profile on this machine. Put the keys in variables",
    );
  }
  return t("Postman can't get a token with a device code. Pick another way");
}

/** The kind of field holding a literal secret, for example `header Authorization`. */
export function plainLabel({ part, field }: PlainSecret): string {
  switch (part) {
    case 'header':
      return t('header {field}', { field });
    case 'param':
      return t('param {field}', { field });
    case 'auth':
      return t('auth: {field}', { field });
    case 'url':
      return t('URL');
    case 'body':
      return field ? t('saved body “{field}”', { field }) : t('body');
    case 'formField':
      return field ? t('form field {field}', { field }) : t('form field');
    case 'scriptBefore':
      return t('pre-request script');
    case 'scriptAfter':
      return t('post-response script');
    case 'check':
      return field ? t('check on {field}', { field }) : t('check');
    case 'example':
      return t('example “{field}”', { field });
    case 'variable':
      return t('variable {field}', { field });
    case 'message':
      return field ? t('message “{field}”', { field }) : t('the message being written');
    case 'proxy':
      return t('own proxy');
    case 'text':
      return t('name, description or other text');
  }
}
