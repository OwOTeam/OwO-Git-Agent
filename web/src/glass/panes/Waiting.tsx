import { TriangleAlert } from 'lucide-react';
import { useI18n } from '../../i18n';
import { useOperation } from '../../logic/project';
import { Btn, Icon } from '../kit';
import type { PaneProps } from './shared';

/** A merge or rebase that waits. Orange, because it has to be finished. */
export function Waiting({ project, status, refresh }: PaneProps) {
  const { t } = useI18n();
  const operation = useOperation(project, status, refresh);
  return (
    <div className="note" role="status">
      <Icon of={TriangleAlert} />
      <div>
        <p>
          <strong>{operation.title}</strong> {operation.progress}
        </p>
        <p>{operation.state}</p>
        <div className="row">
          {operation.left === 0 && (
            <Btn kind="primary" busy={operation.busy === 'continue'} onClick={operation.proceed}>
              {operation.finish}
            </Btn>
          )}
          {operation.canSkip && (
            <Btn busy={operation.busy === 'skip'} onClick={operation.skip}>
              {t('operation.skip')}
            </Btn>
          )}
          <Btn kind="remove" busy={operation.busy === 'abort'} onClick={operation.abort}>
            {t('operation.abort')}
          </Btn>
        </div>
      </div>
    </div>
  );
}
