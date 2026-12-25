import { useState } from 'react';
import type { LogoChoice } from '../api/types';
import { useI18n } from '../i18n';
import type { LogoQuestion } from '../logic/logo';
import { LogoChoices } from '../features/pictures';
import { Btn } from './kit';
import { Window } from './Window';

export function LogoAlert({ question }: { question: LogoQuestion }) {
  const { t } = useI18n();
  const { project, candidates, busy, close, choose } = question;
  const [choice, setChoice] = useState<LogoChoice>({ kind: 'file', path: candidates[0]! });
  return (
    <Window
      title={t('logo.question', { project: project.name })}
      stays
      onClose={close}
      footer={
        <>
          <Btn data-focus onClick={close}>
            {t('logo.later')}
          </Btn>
          <Btn kind="primary" busy={busy} onClick={() => choose(choice)}>
            {t('logo.use')}
          </Btn>
        </>
      }
    >
      <p>{t('logo.question_text', { count: candidates.length })}</p>
      <LogoChoices project={project} candidates={candidates} value={choice} onChange={setChoice} />
    </Window>
  );
}
