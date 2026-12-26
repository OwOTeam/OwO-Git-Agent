import { useI18n } from '../../i18n';
import { useTools } from '../../logic/tools';
import { useFamily } from '../../logic/trees';
import { useKit } from '../../parts/kit';
import { StarWindow } from '../about/Star';
import { TalkConsent } from '../board/TalkSources';
import { ModelWindow } from '../chats/ModelPicker';
import { MissedWindow } from '../holding/MissedWindow';
import { IgnoreFile } from '../ignore/IgnoreFile';
import { Reason } from '../ignore/Reason';
import { Rules } from '../ignore/Rules';
import { Leaks } from '../leaks/Leaks';
import { PackWindow } from '../pack/PackWindow';
import { Packages } from '../packages/Packages';
import { QueueWindow } from '../queue/QueueWindow';
import { Secrets } from '../secrets/Secrets';
import { Storage } from '../storage/Storage';
import { NewestSubmodule } from '../submodules/NewestSubmodule';
import { NewSubmodule } from '../submodules/NewSubmodule';
import { SubmoduleAddress } from '../submodules/SubmoduleAddress';
import { Submodules } from '../submodules/Submodules';
import { UpdateSubmodules } from '../submodules/UpdateSubmodules';
import { NewTree } from '../trees/NewTree';
import { Trees } from '../trees/Trees';
import { RequestWindow } from '../visits/RequestWindow';
import { VisitsWindow } from '../visits/VisitsWindow';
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
  const { home } = useFamily();
  if (!tool) return null;
  if (tool.kind === 'consent') return <TalkConsent onClose={close} />;
  if (tool.kind === 'queue') return <QueueWindow onClose={close} />;
  if (tool.kind === 'visits') return <VisitsWindow onClose={close} />;
  if (tool.kind === 'missed') return <MissedWindow all={tool.all} onClose={close} />;
  if (tool.kind === 'star') return <StarWindow key={String(tool.problem)} problem={tool.problem} byItself={tool.byItself} />;
  if (tool.kind === 'request') return <RequestWindow key={tool.id} id={tool.id} onClose={close} />;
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
    case 'model':
      return <ModelWindow project={project} onClose={close} />;
    case 'pack':
      return <PackWindow project={project} onClose={close} />;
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
    case 'storage':
      return (
        <Window title={`${t('storage.title')} · ${project.name}`} wide onClose={close}>
          <Storage project={project} />
        </Window>
      );
    case 'packages':
      return (
        <Window title={`${t('packages.title')} · ${project.name}`} wide onClose={close}>
          <Packages project={project} />
        </Window>
      );
    case 'trees':
      return (
        <Window title={`${t('trees.title')} · ${home(project).name}`} wide onClose={close}>
          <Trees project={project} />
        </Window>
      );
    case 'new_tree':
      return <NewTree project={project} first={tool.first} onClose={close} />;
    case 'submodules':
      return (
        <Window title={`${t('submodules.title')} · ${project.name}`} wide onClose={close}>
          <Submodules project={project} />
        </Window>
      );
    case 'new_submodule':
      return <NewSubmodule project={project} back={tool.back ?? false} />;
    case 'submodule_address':
      return <SubmoduleAddress project={project} one={tool.one} />;
    case 'newest_submodule':
      return <NewestSubmodule project={project} one={tool.one} />;
    case 'update_submodules':
      return <UpdateSubmodules project={project} paths={tool.paths} back={tool.back ?? false} />;
    case 'ignore':
      return (
        <Window title={`${t('ignore.title')} · ${project.name}`} wide onClose={close}>
          <Rules project={project} />
        </Window>
      );
    case 'ignore_file':
      return <IgnoreFile project={project} path={tool.path} onClose={close} />;
    case 'ignored':
      return (
        <Window title={tool.path} onClose={close}>
          <Reason project={project} path={tool.path} asked />
        </Window>
      );
    case 'leaks':
      return (
        <Window title={`${t('leaks.title')} · ${project.name}`} wide onClose={close}>
          <Leaks project={project} />
        </Window>
      );
    case 'secrets':
      return <Secrets project={project} before={tool.before} first={tool.first} answer={tool.answer} />;
    case 'talk':
      return (
        <Window title={tool.source.title || t('board.untitled')} wide onClose={close}>
          <Talk project={project} source={tool.source} toWords={tool.toWords} ofHelper={tool.ofHelper} />
        </Window>
      );
  }
}
