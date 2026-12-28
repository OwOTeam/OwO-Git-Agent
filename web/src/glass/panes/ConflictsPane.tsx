import { Check, CheckCircle2, Circle, EqualApproximately, FileCheck, Lightbulb, Trash2, TriangleAlert } from 'lucide-react';
import type { BlockSuggestion, ConflictBlock, ConflictKind, Side } from '../../api/types';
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
import { Columns } from '../Columns';
import { useFrame } from '../frame';
import { Btn, Disclose, Icon, Loading, Problem, Statement } from '../kit';
import { Gliding } from '../../parts/Gliding';
import type { PaneProps } from './shared';
import { Waiting } from './Waiting';

interface Sides {
  ours: Side;
  theirs: Side;
}

export function ConflictsPane(props: PaneProps) {
  const { project, status } = props;
  const { overview, path, select, why } = useConflicts(project, status);
  const { showRight } = useFrame();
  const list = (sides?: Sides) => (
    <>
      {status.operation && <Waiting {...props} />}
      {why && <p>{why}</p>}
      {sides && (
        <dl className="sides">
          <SideLine letter="A" side={sides.ours} />
          <SideLine letter="B" side={sides.theirs} />
        </dl>
      )}
      <ConflictFiles
        {...props}
        path={path}
        onSelect={(next) => {
          select(next);
          showRight();
        }}
      />
    </>
  );
  if (!overview.data || !path) {
    return (
      <Columns
        left={
          <>
            {list()}
            {overview.error ? <Problem error={overview.error} onRetry={overview.reload} /> : <Loading />}
          </>
        }
      />
    );
  }
  const { ours, theirs } = overview.data;
  return (
    <Resolver
      key={`${path}:${status.operation?.step}`}
      {...props}
      path={path}
      ours={ours}
      theirs={theirs}
      list={list({ ours, theirs })}
    />
  );
}

function ConflictFiles({ status, path, onSelect }: PaneProps & { path: string | undefined; onSelect: (path: string) => void }) {
  const { t } = useI18n();
  return (
    <Gliding className="rows" aria-label={t('tab.conflicts')}>
      {status.conflicts.map((entry) => (
        <li key={entry.path}>
          <button
            type="button"
            className="pickrow"
            aria-current={entry.path === path || undefined}
            onClick={() => onSelect(entry.path)}
          >
            <Icon of={TriangleAlert} className="alarm-ink" />
            <span className="two">
              <span className="name">{entry.path}</span>
              <span className="small muted">{t(`conflict.${entry.kind}`)}</span>
            </span>
          </button>
        </li>
      ))}
    </Gliding>
  );
}

function SideLine({ letter, side }: { letter: 'A' | 'B'; side: Side }) {
  const { t } = useI18n();
  return (
    <div>
      <span className={`letter ${letter.toLowerCase()}`} aria-hidden>
        {letter}
      </span>
      <dt>
        <span className="sr">{letter}: </span>
        {t(`side.${side.role}`)}
      </dt>
      <dd className="small muted">{[side.name, side.commit?.subject].filter(Boolean).join(' · ')}</dd>
    </div>
  );
}

function Resolver({ project, path, ours, theirs, refresh, list }: PaneProps & Sides & { path: string; list: React.ReactNode }) {
  const { t } = useI18n();
  const resolver = useResolver(project, path, refresh);
  const { file, blocks, open, suggestion, busy } = resolver;
  const whole = { busy, resolveWhole: resolver.resolveWhole, ours, theirs };
  const { segments = [], opaque = false, kind, submodule } = file.data ?? {};
  return (
    <Columns
      left={list}
      rightKey={path}
      rightLabel={path}
      foot={
        blocks.length > 0 && (
          <div className="foot-bar glass thick">
            <span role="status">{open ? t('conflict.open', { count: open }) : t('conflict.all_decided')}</span>
            <Btn kind="primary" icon={CheckCircle2} disabled={open > 0} busy={busy === 'save'} onClick={resolver.save}>
              {t('conflict.save')}
            </Btn>
          </div>
        )
      }
      right={
        <>
          <div className="line">
            <h2 data-copyable>{path}</h2>
            {blocks.length > 0 && (
              <WriteWithAi
                label={t('conflict.suggest')}
                stopLabel={t('assistant.stop')}
                icon={Lightbulb}
                writing={resolver.suggesting}
                onStart={resolver.suggest}
                onStop={resolver.stopSuggesting}
              />
            )}
          </div>
          {file.error && <Problem error={file.error} onRetry={file.reload} />}
          {file.error?.code === 'markers_broken' && <WholeFile {...whole} edited />}
          {file.loading && <Loading />}
          {resolver.progress && <Loading label={resolver.progress} />}
          {suggestion && (
            <Statement from="inf">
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
              <p className="small">{t('conflict.ai_note')}</p>
            </Statement>
          )}
          {submodule && (
            <SubmoduleConflict project={project} path={path} sides={submodule} ours={ours} theirs={theirs} resolver={resolver} />
          )}
          {file.data && opaque && !submodule && <WholeFile {...whole} kind={kind} />}
          {file.data && !opaque && blocks.length === 0 && (
            <div className="card stack">
              <p>{t('conflict.already_edited')}</p>
              <div className="row">
                <Btn kind="primary" busy={busy === 'as_is'} onClick={() => resolver.resolveWhole('as_is', t('conflict.accept'))}>
                  {t('conflict.accept')}
                </Btn>
              </div>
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
        </>
      }
    />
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
  const { choose, input } = useConflictResult(block, text, onText);
  const decided = text !== undefined;
  const fromAi = suggestion !== undefined && text === suggestion.text;
  const name = t('conflict.number', { number: block.index + 1, total });
  return (
    <section className="card stack" aria-label={name}>
      <div className="row">
        <h3>{name}</h3>
        <span className={`tag ${decided ? 'ok' : 'bad'}`}>
          <Icon of={decided ? Check : TriangleAlert} />
          {t(decided ? 'conflict.decided' : 'conflict.undecided')}
        </span>
        {fromAi && (
          <span className="tag inf">
            <Icon of={EqualApproximately} />
            {t(`confidence.${suggestion.confidence}`)}
          </span>
        )}
      </div>
      <div className="pair">
        <Version letter="a" title={sideTitle(ours, t)} text={block.ours} path={path} />
        <Version letter="b" title={sideTitle(theirs, t)} text={block.theirs} path={path} />
      </div>
      {block.base !== null && (
        <Disclose summary={t('conflict.before')}>
          <pre className="raw">{block.base ? <Code text={block.base} path={path} /> : t('conflict.nothing')}</pre>
        </Disclose>
      )}
      {suggestion?.reason && (
        <Statement from="inf">
          <p>{suggestion.reason}</p>
        </Statement>
      )}
      <div className="row conflict-choices" role="group" aria-label={t('conflict.choose')}>
        {choicesFor(block, t).map((choice) => (
          <Btn
            key={choice.id}
            icon={text === choice.text ? CheckCircle2 : Circle}
            aria-pressed={text === choice.text}
            onClick={() => choose(choice.text)}
          >
            {choice.label}
          </Btn>
        ))}
        {suggestion && !fromAi && (
          <Btn icon={EqualApproximately} onClick={() => choose(suggestion.text)}>
            {t('conflict.use_ai')}
          </Btn>
        )}
        {decided && (
          <Btn kind="quiet" onClick={() => choose(undefined)}>
            {t('conflict.reset')}
          </Btn>
        )}
      </div>
      <label className="field">
        <span className="small">
          <strong>{t('conflict.result')}</strong>
        </span>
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
    <figure className={`version ${letter}`}>
      <figcaption>
        <span className={`letter ${letter}`}>{letter.toUpperCase()}</span> {title}
      </figcaption>
      <pre>{text ? <Code text={text} path={path} /> : <em>{t('conflict.nothing')}</em>}</pre>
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
    <div className="card stack">
      <p>{t(missing.ours || missing.theirs ? 'conflict.deleted_hint' : 'conflict.whole_hint')}</p>
      <Btn
        kind={missing.ours ? 'remove' : undefined}
        icon={missing.ours ? Trash2 : FileCheck}
        busy={busy === 'ours'}
        onClick={() => resolveWhole('ours', labels.ours)}
      >
        {labels.ours}
      </Btn>
      <Btn
        kind={missing.theirs ? 'remove' : undefined}
        icon={missing.theirs ? Trash2 : FileCheck}
        busy={busy === 'theirs'}
        onClick={() => resolveWhole('theirs', labels.theirs)}
      >
        {labels.theirs}
      </Btn>
      {edited && (
        <Btn kind="primary" busy={busy === 'as_is'} onClick={() => resolveWhole('as_is', t('conflict.accept'))}>
          {t('conflict.accept')}
        </Btn>
      )}
    </div>
  );
}
