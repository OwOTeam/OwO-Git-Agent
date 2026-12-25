import { useState } from 'react';
import type { LogoChoice } from '../../api/types';
import { useI18n } from '../../i18n';
import type { LogoQuestion } from '../../logic/logo';
import { LogoChoices } from '../../features/pictures';
import { Button, Dialog } from './ui';

export function LogoDialog({ question }: { question: LogoQuestion }) {
  const { t } = useI18n();
  const { project, candidates, busy, close, choose } = question;
  const [choice, setChoice] = useState<LogoChoice>({ kind: 'file', path: candidates[0]! });
  return (
    <Dialog
      title={t('logo.question', { project: project.name })}
      stays
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{t('logo.later')}</Button>
          <Button tone="primary" busy={busy} onClick={() => choose(choice)}>
            {t('logo.use')}
          </Button>
        </>
      }
    >
      <p>{t('logo.question_text', { count: candidates.length })}</p>
      <LogoChoices project={project} candidates={candidates} value={choice} onChange={setChoice} />
    </Dialog>
  );
}
