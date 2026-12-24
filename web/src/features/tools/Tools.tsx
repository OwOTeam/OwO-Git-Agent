import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useKit } from '../../parts/kit';
import { Compare } from './Compare';
import { FileStory } from './FileStory';
import { Remotes } from './Remotes';
import { Steps } from './Steps';
import { Talk } from './Talk';
import { Tidy } from './Tidy';
import './tools.css';

/** The window of a tool that is open, on top of the project. */
export function Tools() {
  const { t } = useI18n();
  const { tool, close } = useTools();
  const { Window } = useKit();
  if (!tool) return null;
  const { project } = tool;
  switch (tool.kind) {
    case 'compare':
      return (
        <Window title={t('compare.title')} wide onClose={close}>
          <Compare project={project} from={tool.from} to={tool.to} />
        </Window>
      );
    case 'file':
      return (
        <Window title={tool.path.split('/').at(-1)!} wide onClose={close}>
          <FileStory project={project} path={tool.path} commit={tool.commit} view={tool.view} />
        </Window>
      );
    case 'tidy':
      return <Tidy project={project} onClose={close} />;
    case 'remotes':
      return (
        <Window title={`${t('remote.title')} · ${project.name}`} onClose={close}>
          <Remotes project={project} />
        </Window>
      );
    case 'steps':
      return (
        <Window title={t('steps.title')} wide onClose={close}>
          <Steps project={project} />
        </Window>
      );
    case 'talk':
      return (
        <Window title={tool.source.title || t('board.untitled')} wide onClose={close}>
          <Talk project={project} source={tool.source} />
        </Window>
      );
  }
}
