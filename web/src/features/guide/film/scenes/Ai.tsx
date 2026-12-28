import { PenLine } from 'lucide-react';
import { useI18n } from '../../../../i18n';
import { useKit } from '../../../../parts/kit';
import { WriteWithAi } from '../../../WriteWithAi';
import { Frame, type SceneProps } from '../parts';
import { FILES } from '../sample';

/** A model drafts the message of a commit, and then the user decides which model that is. */
export function AiScene({ step, beat, still }: SceneProps) {
  const { t } = useI18n();
  const { Button, Card, Field, Files, names } = useKit();
  if (step > 0) {
    const used = beat > 1 ? 'gateway' : 'cloud';
    return (
      <div className="film-moving film-middle">
        <section className="film-card">
          <h3>{t('settings.models')}</h3>
          <Card title={t('services.who')}>
            <Field label={t('services.questions')}>
              <span data-at="gateway">
                <select className={names.input} value={used} onChange={() => {}}>
                  <option value="cloud">OpenAI API</option>
                  <option value="local">Ollama</option>
                  <option value="gateway">{t('models.gateway')}</option>
                </select>
              </span>
            </Field>
          </Card>
        </section>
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
              <WriteWithAi
                label={t('commit.suggest')}
                stopLabel={t('commit.stop_writing')}
                icon={PenLine}
                writing={beat === 2 && !still}
                onStart={() => {}}
                onStop={() => {}}
              />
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
