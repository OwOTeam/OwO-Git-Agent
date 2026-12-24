import { SquareArrowOutUpRight } from 'lucide-react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import type { Place } from '../../logic/content';
import { usePlayOutside } from '../../logic/playOutside';
import { useKit } from '../../parts/kit';

/** The way out for a sound or film that cannot be played here. */
export function PlayOutside({ project, place }: { project: Project; place: Place }) {
  const { t } = useI18n();
  const { Button } = useKit();
  const outside = usePlayOutside(project, place);
  if (!outside) return null;
  return (
    <Button icon={SquareArrowOutUpRight} busy={outside.busy} onClick={() => void outside.play()}>
      {t('preview.play_outside')}
    </Button>
  );
}
