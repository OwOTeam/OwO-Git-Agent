import { RefreshCw } from 'lucide-react';
import type { ReactNode } from 'react';
import { useI18n } from '../i18n';
import { useKit } from '../parts/kit';
import { OutLink } from '../parts/OutLink';
import { Address } from './Address';

const TOOL = 'https://cli.github.com';
const TOOL_ON_LINUX = 'https://github.com/cli/cli/blob/trunk/docs/install_linux.md';
/** The user runs it. This program installs nothing. */
const COMMANDS: Record<string, string> = { windows: 'winget install --id GitHub.cli -e', macos: 'brew install gh' };

const RIGHTS = ['repo', 'workflow'];
/** Only for whoever manages signing keys here. */
const FOR_KEYS = 'write:gpg_key';
/** GitHub ticks the boxes that are named in `scopes`. */
const NEW_TOKEN = `https://github.com/settings/tokens/new?scopes=${RIGHTS.join(',')}`;

/** Opens the form itself. The page before it has two lists, and only one takes this key. */
const NEW_KEY = 'https://github.com/settings/gpg/new';

interface MissingToolProps {
  /** Where the program runs. This page can be open on another computer. */
  system: string;
  busy: boolean;
  onLook: () => void;
}

/** How to get the command line tool of GitHub, which is needed to sign in. */
export function MissingTool({ system, busy, onLook }: MissingToolProps) {
  const { t } = useI18n();
  const { Button, Note, names } = useKit();
  const command = COMMANDS[system];
  return (
    <>
      <Note>{t('github.no_gh')}</Note>
      {command && (
        <div className="setup-command">
          <p>{t('github.install_with')}</p>
          <Address command text={command} label={t('github.copy_command')} />
        </div>
      )}
      <div className={names.row}>
        <Button icon={RefreshCw} busy={busy} onClick={onLook}>
          {t('github.look_again')}
        </Button>
        <OutLink href={TOOL}>{t('github.tool_page')}</OutLink>
        {system === 'linux' && <OutLink href={TOOL_ON_LINUX}>{t('github.tool_on_linux')}</OutLink>}
      </div>
    </>
  );
}

/** From the page of GitHub to a token in the field below. */
export function TokenSteps({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  return (
    <ol className="setup-steps">
      <li>
        <OutLink href={NEW_TOKEN}>{t('github.token_page')}</OutLink>
        <p>{t('github.token_rights', { rights: RIGHTS.join(', '), keys: FOR_KEYS })}</p>
      </li>
      <li>{t('github.token_create')}</li>
      <li>{children}</li>
    </ol>
  );
}

/** Adding the public key without signing in here. `children` copies it. */
export function KeySteps({ children }: { children: ReactNode }) {
  const { t } = useI18n();
  return (
    <>
      <p>{t('github.by_hand_which')}</p>
      <ol className="setup-steps">
        <li>{children}</li>
        <li>
          <OutLink href={NEW_KEY}>{t('github.key_page')}</OutLink>
          <p>{t('github.key_place')}</p>
        </li>
        <li>{t('github.key_paste')}</li>
      </ol>
    </>
  );
}
