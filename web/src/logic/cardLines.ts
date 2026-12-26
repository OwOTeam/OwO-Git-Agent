import { api } from '../api/client';
import type { Card, LabelChange, Project, SeenLine, WrittenLine } from '../api/types';
import { useI18n } from '../i18n';
import { announce } from '../lib/changed';
import type { Changes } from './boardOrder';
import { useShell } from './shell';

/**
 * Everything that writes into the line of a card. A request says which line the
 * user has seen, and not which card. The program changes that line or nothing.
 */
export function useCardLines(project: Project, { change, undo }: Changes) {
  const { t } = useI18n();
  const { notify } = useShell();
  const url = `/projects/${project.id}/board/lines`;
  const written = async (request: Promise<WrittenLine>) => {
    const answer = await request;
    // The file is changed now, which the other views show.
    announce(project.id);
    return answer;
  };
  const put = (line: SeenLine, ticked: boolean) => written(api.put<WrittenLine>(`${url}/tick`, { line, ticked }));
  return {
    preview: (line: SeenLine, labels: string[]) => api.post<LabelChange>(`${url}/labels/preview`, { line, labels }),
    label: (line: SeenLine, labels: string[]) => written(api.put<WrittenLine>(`${url}/labels`, { line, labels })),
    /** Changes one box. The card follows the file. */
    tick: async ({ line }: Card, ticked: boolean) => {
      if (!line) return false;
      let now = line;
      const send = async (value: boolean) => {
        const answer = await put(now, value);
        now = answer.line;
        return answer.board;
      };
      if (!(await change('tick', () => send(ticked)))) return false;
      notify({ tone: 'ok', title: t('board.ticked', { file: line.path }), action: undo(() => send(!ticked)) });
      return true;
    },
  };
}
