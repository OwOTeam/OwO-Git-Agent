import { Check, Cloud, Monitor, PenLine, Waypoints } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { Frame, type SceneProps } from '../parts';
import { FILES } from '../sample';

const SOURCES = [
  { id: 'cloud', icon: Cloud },
  { id: 'local', icon: Monitor },
  { id: 'gateway', icon: Waypoints },
] as const;

/** A model drafts the message of a commit, and then the user decides which model that is. */
export function AiScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Files, Tag, names } = useKit();
  if (step > 0) {
    const used = beat > 1 ? 'gateway' : 'cloud';
    const words = { cloud: t('film.ai_cloud'), local: t('film.ai_local'), gateway: t('film.ai_own') };
    return (
      <div className="film-moving film-middle">
        <div className="film-card">
          <h3>{t('services.questions')}</h3>
          <ul className="film-sources">
            {SOURCES.map(({ id, icon: Icon }) => (
              <li key={id} data-at={id} aria-current={id === used || undefined}>
                <Icon size={20} aria-hidden />
                <div>
                  <strong>{t(`models.${id}`)}</strong>
                  <span className={names.muted}>{words[id]}</span>
                </div>
                {id === used && (
                  <Tag tone="active" icon={Check}>
                    {t('models.in_use')}
                  </Tag>
                )}
              </li>
            ))}
          </ul>
        </div>
      </div>
    );
  }
  const isWritten = beat > 2;
  return (
    <Frame view="changes">
      <div className="film-ask">
        <h3>
          {t('changes.staged')} <span className={names.muted}>{FILES.length}</span>
        </h3>
        <Files label="" files={FILES} selected={null} onSelect={() => {}} />
        <div className="film-draft">
          <p data-empty={!isWritten || undefined}>
            {isWritten ? <span className={still ? undefined : 'film-typed'}>{t('film.message')}</span> : t('commit.placeholder')}
          </p>
          <div className="film-draft__foot">
            <span data-at="suggest">
              <Button kind="quiet" icon={PenLine} busy={beat === 2 && !still}>
                {t('commit.suggest')}
              </Button>
            </span>
            <Button kind="primary" disabled={!isWritten}>
              {t('commit.button', { count: FILES.length })}
            </Button>
          </div>
        </div>
      </div>
    </Frame>
  );
}
