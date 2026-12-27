import type { ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { useAddedConsent, useFirstPolicies } from '../../logic/addedConsent';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { CloudChoice } from '../AiChoices';
import './addedConsent.css';

/** A logo can be found after the question is open. It waits, too. */
export function AddedConsent({ children }: { children: ReactNode }) {
  const question = useAddedConsent();
  return question ? <Question {...question} /> : children;
}

function Question({ projects, close }: NonNullable<ReturnType<typeof useAddedConsent>>) {
  const { t } = useI18n();
  const { Button, Choice, Window, names } = useKit();
  const state = useFirstPolicies(projects, close);
  const { busy, save } = state;
  const single = projects.length === 1 ? projects[0] : null;
  return (
    <Window
      title={single ? t('consent.title', { project: single.name }) : t('consent.projects')}
      describedBy="added-cloud"
      stays
      wide={!single}
      onClose={state.close}
      footer={
        single ? (
          <>
            <Button first disabled={busy !== null} onClick={state.close}>
              {t('logo.later')}
            </Button>
            <Button busy={busy === 'local_only'} disabled={busy === 'allow'} onClick={() => save('local_only')}>
              {t('consent.local_only')}
            </Button>
            <Button kind="primary" busy={busy === 'allow'} disabled={busy === 'local_only'} onClick={() => save('allow')}>
              {t('consent.allow')}
            </Button>
          </>
        ) : (
          <Button kind="primary" busy={busy === 'save'} onClick={() => save()}>
            {t('common.save')}
          </Button>
        )
      }
    >
      <p id="added-cloud">{t('consent.cloud')}</p>
      {!single && (
        <Gliding className="added-policies" data-quiet-bars aria-label={t('permissions.cloud')}>
          {state.rows.map(({ id, label }, index) => (
            <li key={id} data-key={id}>
              <Choice label={label}>
                <CloudChoice
                  label={label}
                  value={state.choice(id)}
                  onChange={(value) => state.choose(id, value)}
                  first={index === 0}
                  busy={busy !== null}
                />
              </Choice>
            </li>
          ))}
        </Gliding>
      )}
      <p className={names.muted}>{t('consent.settings')}</p>
    </Window>
  );
}
