import { PartyPopper } from 'lucide-react';
import type { ComponentProps, ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { SHOWN_NAME } from '../../lib/version';
import { DEVELOPER, REPOSITORY } from '../../logic/about';
import { useEdition, useFreePage, useWhatIsNew } from '../../logic/opening';
import { useUpdate } from '../../logic/update';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { Notes } from '../Notes';
import { Guide } from './Guide';

type Props = ComponentProps<typeof Guide> & {
  /** What else asks by itself. It waits until the windows before it are closed. */
  children?: ReactNode;
};

/** What comes up by itself when the program is opened, one after the other. */
export function Opening({ children, ...guide }: Props) {
  const edition = useEdition();
  const { updated, closeUpdated } = useUpdate();
  if (!useFreePage()) return null;
  if (!edition.isSeen) return <Edition onClose={edition.see} />;
  if (updated) return <Updated version={updated} onClose={closeUpdated} />;
  return (
    <>
      <Guide {...guide} />
      {children}
    </>
  );
}

/** Read aloud together with the title. */
const RULE = 'edition-rule';

/** Everybody has to know it before they use the program, each time. */
function Edition({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Window, names } = useKit();
  const services = DEVELOPER.links.find((link) => link.id === 'services')!;
  return (
    <Window
      title={SHOWN_NAME}
      describedBy={RULE}
      stays
      onClose={onClose}
      footer={
        <Button kind="primary" onClick={onClose} first>
          {t('edition.close')}
        </Button>
      }
    >
      <div className={names.stack}>
        <p id={RULE}>
          <strong>{t('edition.rule')}</strong>
        </p>
        <p>{t('edition.text')}</p>
        <div className={names.row}>
          <OutLink href={`mailto:${DEVELOPER.email}`}>{DEVELOPER.email}</OutLink>
          <OutLink href={services.url}>{services.text}</OutLink>
        </div>
      </div>
    </Window>
  );
}

function Updated({ version, onClose }: { version: string; onClose: () => void }) {
  const { t } = useI18n();
  const { Button, Loading, Window, names } = useKit();
  const { notes, loading } = useWhatIsNew(version);
  return (
    <Window
      title={t('update.done_title')}
      wide={notes !== ''}
      stays
      onClose={onClose}
      footer={
        <Button kind="primary" onClick={onClose} first>
          {t('update.done_close')}
        </Button>
      }
    >
      <div className={names.stack}>
        <p className="opening-done">
          <PartyPopper aria-hidden="true" />
          <span>{t('update.done', { version })}</span>
        </p>
        {loading && <Loading />}
        {notes ? <Notes text={notes} /> : !loading && <OutLink href={`${REPOSITORY}/releases/tag/v${version}`}>{t('update.notes')}</OutLink>}
      </div>
    </Window>
  );
}
