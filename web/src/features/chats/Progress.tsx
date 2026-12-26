import { Check, X } from 'lucide-react';
import { useI18n } from '../../i18n';
import type { Assistant } from '../../logic/assistant';
import { useKit } from '../../parts/kit';
import { RehearsalView } from '../rehearsal/RehearsalView';
import { Looked } from './Looked';
import '../tasks/tasks.css';
import './chats.css';

/** While an answer is on its way: what the model looks up, and what it asks. */
export function Progress({ assistant }: { assistant: Assistant }) {
  const { t } = useI18n();
  const { Loading } = useKit();
  const { answer, live } = assistant;
  if (answer === null) return null;
  return (
    <>
      {/* The question below says more about the last one. */}
      <Looked used={live.asked ? live.used.slice(0, -1) : live.used} live />
      {live.asked ? (
        // Each question has buttons of its own. Otherwise the focus would stay on
        // "Allow once" while the words above it are about another tool.
        <Asked key={live.asked.id} assistant={assistant} />
      ) : (
        <Loading label={t(live.used.length ? 'looked.working' : 'ai.thinking')} />
      )}
    </>
  );
}

function Asked({ assistant }: { assistant: Assistant }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { decide, deciding, live } = assistant;
  const { id, question } = live.asked!;
  const decided = deciding !== null;
  if (question.kind === 'git') {
    return (
      <RehearsalView
        step={{ ...question, id, allowed: null, unanswered: false }}
        agent={t('looked.ai')}
        busy={deciding && `${id} ${deciding !== 'no'}`}
        onAnswer={(allow) => void decide(allow ? 'once' : 'no')}
      />
    );
  }
  return (
    <div className="task__request" role="alert">
      <p>
        <strong>{t('looked.asks', { server: question.server, tool: question.tool })}</strong>
      </p>
      {question.about && <pre className={names.raw}>{question.about}</pre>}
      <p className={names.muted}>{t('looked.asks_hint')}</p>
      <div className={names.row}>
        <Button kind="primary" icon={Check} busy={deciding === 'once'} disabled={decided} onClick={() => void decide('once')}>
          {t('looked.once')}
        </Button>
        <Button busy={deciding === 'always'} disabled={decided} onClick={() => void decide('always')}>
          {t('looked.always')}
        </Button>
        <Button icon={X} busy={deciding === 'no'} disabled={decided} onClick={() => void decide('no')}>
          {t('task.refuse')}
        </Button>
      </div>
    </div>
  );
}
