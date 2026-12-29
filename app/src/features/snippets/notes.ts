import type { Gap, SnippetNote } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { authName } from '../parts/authKinds';

const GAPS: Record<Gap, () => string> = {
  redirects: () => t('This library does not follow redirects on its own.'),
  alwaysRedirects: () => t('This library always follows redirects.'),
  timeout: () => t('This library has no time limit.'),
  insecure: () => t('This library cannot skip checking the TLS certificate.'),
  http2: () => t('This library cannot be told to use HTTP/2.'),
  pickFile: () => t('Browsers only read files the user picks, so the page needs a file input.'),
  formFiles: () => t('This command cannot send files in a form, so the code leaves them out.'),
  partDetails: () => t('File names and content types cannot be set for each part of the form.'),
  textPartType: () => t('The content type of text parts in the form cannot be set.'),
  method: () => t('This library does not accept custom methods.'),
  headerLetters: () => t('This library fails when a header contains accented letters.'),
  emptyHeader: () => t('This library drops headers without a value.'),
  browserHeader: () =>
    t(
      'Browsers do not let a page set some of the headers in this request, such as Cookie or Host.',
    ),
  bodyOfGet: () => t('This library drops the body of GET and HEAD.'),
};

const loginName = (type: string) => authName({ type });
const places = (names: string[]) => names.map((name) => `{{${name}}}`).join(', ');
const quoted = (names: string[]) => names.map((name) => `"${name}"`).join(', ');

/** The explanation of each note, grouped by what the user needs to do. */
export function explain(notes: SnippetNote[]) {
  /** Must be fixed for the code to run right. */
  const wrong: string[] = [];
  /** Masked, can be revealed. */
  const hidden: string[] = [];
  const others: string[] = [];
  for (const note of notes) {
    switch (note.kind) {
      case 'problem':
        wrong.push(sentence(note.text));
        break;
      case 'missing':
        wrong.push(t('No value yet for {names}.', { names: places(note.names) }));
        break;
      case 'secrets':
        hidden.push(
          t('Secret variables are left as names: {names}.', { names: places(note.names) }),
        );
        break;
      case 'masked':
        hidden.push(t('Sensitive values typed into the request were replaced with ****.'));
        break;
      case 'loginMasked':
        hidden.push(
          t('The {login} part is computed from secrets, so it was replaced with ****.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginUnfilled':
        wrong.push(
          t(
            'The {login} part is still **** because it can only be computed once every value is known.',
            {
              login: loginName(note.login),
            },
          ),
        );
        break;
      case 'loginUnsupported':
        wrong.push(
          t("This library can't do {login}, so the code leaves it out.", {
            login: loginName(note.login),
          }),
        );
        break;
      case 'loginFetched':
        if (note.login === 'awsv4') {
          wrong.push(
            t(
              'The AWS keys come from a profile on this machine, so the code has ****. Use the AWS SDK, or sign with the keys of whoever runs it.',
            ),
          );
          break;
        }
        wrong.push(
          t(
            'The {login} token is missing, so the code has ****. Get a token and generate the code again.',
            {
              login: loginName(note.login),
            },
          ),
        );
        break;
      case 'loginExpires':
        others.push(
          t('The {login} signature was computed just now and may expire in a few minutes.', {
            login: loginName(note.login),
          }),
        );
        break;
      case 'scripts':
        others.push(t('Scripts that run before sending are not part of the code.'));
        break;
      case 'cookies':
        others.push(
          t('When sending, the app adds saved cookies: {names}. The code leaves them out.', {
            names: note.names.join(', '),
          }),
        );
        break;
      case 'embedded':
        wrong.push(
          t(
            '{names} is kept inside the request, not on this machine. Save it with the button next to the file name in the Body tab before running the code.',
            { names: note.names.join(', ') },
          ),
        );
        break;
      case 'unchosen':
        wrong.push(
          note.names.length
            ? t('No file is chosen for {names}, so the code uses /path/to/file for now.', {
                names: quoted(note.names),
              })
            : t('No file is chosen for the body, so the code uses /path/to/file for now.'),
        );
        break;
      case 'files':
        others.push(
          t('File paths in the code start from the folder {folder}, so run it there.', {
            folder: note.folder,
          }),
        );
        break;
      case 'gap':
        others.push(GAPS[note.gap]());
        break;
    }
  }
  return { wrong, hidden, others };
}
