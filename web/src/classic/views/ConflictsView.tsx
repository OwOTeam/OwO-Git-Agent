import { Check, CheckCircle2, Circle, EqualApproximately, FileCheck, FileWarning, Lightbulb, Trash2 } from 'lucide-react';
import type { BlockSuggestion, ConflictBlock, ConflictKind, Project, Side, Status } from '../../api/types';
import { Code, CodeLimit } from '../../features/code';
import { CodeField } from '../../features/CodeField';
import { SubmoduleConflict } from '../../features/submodules/SubmoduleConflict';
import { WriteWithAi } from '../../features/WriteWithAi';
import { useI18n } from '../../i18n';
import {
  choicesFor,
  missingSides,
  nearbyLines,
  sideTitle,
  useConflictResult,
  useConflicts,
  useResolver,
  type WholeChoice,
} from '../../logic/conflicts';
import { Gliding } from '../../parts/Gliding';
import { useKit } from '../../parts/kit';
import { Badge, Button, Claim, Loading, Problem } from '../components/ui';

interface Props {
  project: Project;
  status: Status;
  refresh: () => Promise<void>;
}

export function ConflictsView({ project, status, refresh }: Props) {
  const { t } = useI18n();
  const { overview, path, select, why } = useConflicts(project, status);
  if (overview.error) return <Problem error={overview.error} onRetry={overview.reload} />;
  if (!overview.data) return <Loading />;
  const { ours, theirs } = overview.data;
  return (
    <div className="split">
      <div className="split__list">
        <div className="callout">
          <p>{why}</p>
          <dl className="sides">
            <SideLine letter="A" side={ours} />
            <SideLine letter="B" side={theirs} />
          </dl>
        </div>
        <Gliding className="files" aria-label={t('tab.conflicts')}>
          {status.conflicts.map((entry) => (
            <li key={entry.path} className={entry.path === path ? 'files__current' : ''}>
              <button type="button" aria-current={entry.path === path || undefined} onClick={() => select(entry.path)}>
                <FileWarning size={16} className="warning-text" aria-hidden />
                <span className="files__name">{entry.path}</span>
                <span className="files__folder">{t(`conflict.${entry.kind}`)}</span>
              </button>
            </li>
          ))}
        </Gliding>
      </div>
      <div className="split__detail">
        {path && (
          <Resolver
            key={`${path}:${status.operation?.step}`}
            project={project}
            path={path}
            ours={ours}
            theirs={theirs}
            refresh={refresh}
          />
        )}
      </div>
    </div>
  );
}

function SideLine({ letter, side }: { letter: 'A' | 'B'; side: Side }) {
  const { t } = useI18n();
  return (
    <div>
      <dt>
        <span className={`side side--${letter.toLowerCase()}`}>{letter}</span> {t(`side.${side.role}`)}
      </dt>
      <dd>
        {side.name && <span className="mono">{side.name}</span>} {side.commit?.subject}
      </dd>
    </div>
  );
}

interface Sides {
  ours: Side;
  theirs: Side;
}

function Resolver({ project, path, ours, theirs, refresh }: Sides & { project: Project; path: string; refresh: () => Promise<void> }) {
  const { t } = useI18n();
  const resolver = useResolver(project, path, refresh);
  const { file, blocks, open, suggestion, busy } = resolver;
  const whole = { busy, resolveWhole: resolver.resolveWhole, ours, theirs };
  if (file.error) {
    return (
      <>
        <Problem error={file.error} onRetry={file.reload} />
        {file.error.code === 'markers_broken' && <WholeFile {...whole} edited />}
      </>
    );
  }
  if (!file.data) return <Loading />;
  const { segments, opaque, kind, submodule } = file.data;
  return (
    <div className="resolver">
      <header className="resolver__header">
        <h2 className="detail-title mono">{path}</h2>
        {!opaque && blocks.length > 0 && (
          <WriteWithAi
            label={t('conflict.suggest')}
            stopLabel={t('assistant.stop')}
            icon={Lightbulb}
            writing={resolver.suggesting}
            onStart={resolver.suggest}
            onStop={resolver.stopSuggesting}
          />
        )}
      </header>
      {resolver.progress && (
        <p className="hint" role="status">
          {resolver.progress}
        </p>
      )}
      {suggestion && (
        <Claim>
          <p className="prose">{suggestion.summary}</p>
          {suggestion.checks.length > 0 && (
            <>
              <p>{t('conflict.checks')}</p>
              <ul className="bullets">
                {suggestion.checks.map((check) => (
                  <li key={check}>{check}</li>
                ))}
              </ul>
            </>
          )}
          <p className="hint">{t('conflict.ai_note')}</p>
        </Claim>
      )}
      {submodule && (
        <SubmoduleConflict project={project} path={path} sides={submodule} ours={ours} theirs={theirs} resolver={resolver} />
      )}
      {opaque && !submodule && <WholeFile {...whole} kind={kind} />}
      {!opaque && blocks.length === 0 && (
        <div className="callout">
          <p>{t('conflict.already_edited')}</p>
          <Button tone="primary" busy={busy === 'as_is'} onClick={() => resolver.resolveWhole('as_is', t('conflict.accept'))}>
            {t('conflict.accept')}
          </Button>
        </div>
      )}
      <CodeLimit text={segments.map((segment) => (segment.type === 'common' ? segment.text : segment.ours + segment.theirs)).join('')} path={path} />
      {segments.map((segment, at) =>
        segment.type === 'common' ? (
          <pre key={at} className="context">
            <Code text={nearbyLines(segment.text, at === 0, at === segments.length - 1)} path={path} />
          </pre>
        ) : (
          <Block
            key={`${file.data?.version}:${at}`}
            path={path}
            block={segment}
            total={blocks.length}
            ours={ours}
            theirs={theirs}
            text={resolver.texts[segment.index]}
            suggestion={resolver.suggestionFor(segment.index)}
            onText={(text) => resolver.decide(segment.index, text)}
          />
        ),
      )}
      {blocks.length > 0 && (
        <footer className="resolver__footer">
          <span role="status">{open ? t('conflict.open', { count: open }) : t('conflict.all_decided')}</span>
          <Button tone="primary" icon={CheckCircle2} disabled={open > 0} busy={busy === 'save'} onClick={resolver.save}>
            {t('conflict.save')}
          </Button>
        </footer>
      )}
    </div>
  );
}

interface BlockProps extends Sides {
  path: string;
  block: ConflictBlock;
  total: number;
  text: string | undefined;
  suggestion?: BlockSuggestion;
  onText: (text: string | undefined) => void;
}

function Block({ path, block, total, ours, theirs, text, suggestion, onText }: BlockProps) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  const { choose, input } = useConflictResult(block, text, onText);
  const decided = text !== undefined;
  const fromAi = suggestion !== undefined && text === suggestion.text;
  const name = t('conflict.number', { number: block.index + 1, total });
  return (
    <section className={`block ${decided ? 'block--decided' : ''}`} aria-label={name}>
      <header>
        <h3>{name}</h3>
        <Badge tone={decided ? 'plain' : 'warning'}>
          {decided && <Check size={12} aria-hidden />}
          {t(decided ? 'conflict.decided' : 'conflict.undecided')}
        </Badge>
        {fromAi && (
          <Badge tone="ai">
            <EqualApproximately size={12} aria-hidden /> {t(`confidence.${suggestion.confidence}`)}
          </Badge>
        )}
      </header>
      <div className="block__sides">
        <Version letter="a" title={sideTitle(ours, t)} text={block.ours} path={path} />
        <Version letter="b" title={sideTitle(theirs, t)} text={block.theirs} path={path} />
      </div>
      {block.base !== null && (
        <Disclose summary={t('conflict.before')}>
          <pre className="code">{block.base ? <Code text={block.base} path={path} /> : t('conflict.nothing')}</pre>
        </Disclose>
      )}
      {suggestion?.reason && (
        <Claim>
          <p>{suggestion.reason}</p>
        </Claim>
      )}
      <div className="inline" role="group" aria-label={t('conflict.choose')}>
        {choicesFor(block, t).map((choice) => (
          <Button
            key={choice.id}
            icon={text === choice.text ? CheckCircle2 : Circle}
            aria-pressed={text === choice.text}
            onClick={() => choose(choice.text)}
          >
            {choice.label}
          </Button>
        ))}
        {suggestion && !fromAi && (
          <Button icon={EqualApproximately} onClick={() => choose(suggestion.text)}>
            {t('conflict.use_ai')}
          </Button>
        )}
        {decided && (
          <Button tone="quiet" onClick={() => choose(undefined)}>
            {t('conflict.reset')}
          </Button>
        )}
      </div>
      <label className="field">
        <span className="field__label">{t('conflict.result')}</span>
        <div className="code-field">
          <CodeField path={path} placeholder={t('conflict.result_hint')} {...input} />
        </div>
      </label>
    </section>
  );
}

function Version({ letter, title, text, path }: { letter: 'a' | 'b'; title: string; text: string; path: string }) {
  const { t } = useI18n();
  return (
    <figure className={`version version--${letter}`}>
      <figcaption>
        <span className={`side side--${letter}`}>{letter.toUpperCase()}</span> {title}
      </figcaption>
      <pre className="code">{text ? <Code text={text} path={path} /> : <em>{t('conflict.nothing')}</em>}</pre>
    </figure>
  );
}

interface WholeProps extends Sides {
  busy: string | null;
  resolveWhole: (choice: WholeChoice, label: string) => void;
  kind?: ConflictKind;
  edited?: boolean;
}

/** For files without readable text, and for "one side deleted it". */
function WholeFile({ busy, resolveWhole, ours, theirs, kind, edited }: WholeProps) {
  const { t } = useI18n();
  const missing = missingSides(kind);
  const labels = {
    ours: t(missing.ours ? 'conflict.delete_like' : 'conflict.keep_from', { side: `A · ${sideTitle(ours, t)}` }),
    theirs: t(missing.theirs ? 'conflict.delete_like' : 'conflict.keep_from', { side: `B · ${sideTitle(theirs, t)}` }),
  };
  return (
    <div className="callout">
      <p>{t(missing.ours || missing.theirs ? 'conflict.deleted_hint' : 'conflict.whole_hint')}</p>
      <div className="stack">
        <Button
          tone={missing.ours ? 'remove' : undefined}
          icon={missing.ours ? Trash2 : FileCheck}
          busy={busy === 'ours'}
          onClick={() => resolveWhole('ours', labels.ours)}
        >
          {labels.ours}
        </Button>
        <Button
          tone={missing.theirs ? 'remove' : undefined}
          icon={missing.theirs ? Trash2 : FileCheck}
          busy={busy === 'theirs'}
          onClick={() => resolveWhole('theirs', labels.theirs)}
        >
          {labels.theirs}
        </Button>
        {edited && (
          <Button tone="primary" busy={busy === 'as_is'} onClick={() => resolveWhole('as_is', t('conflict.accept'))}>
            {t('conflict.accept')}
          </Button>
        )}
      </div>
    </div>
  );
}
