import { SendHorizontal, Sparkles, Square, Trash2, X } from 'lucide-react';
import { useEffect, useRef } from 'react';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useAssistant } from '../../logic/assistant';
import { Button, IconButton } from './ui';

export function Assistant({ project, onClose }: { project: Project; onClose: () => void }) {
  const { t } = useI18n();
  const { messages, question, setQuestion, answer, ask, stop, clear, ideas } = useAssistant(project);
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Braces matter: newer browsers return a promise here, and React would
    // take it for a clean-up function.
    end.current?.scrollIntoView({ block: 'end' });
  }, [messages, answer]);

  return (
    <aside className="assistant" aria-label={t('assistant.title')}>
      <header>
        <h2>
          <Sparkles size={18} aria-hidden /> {t('assistant.title')}
        </h2>
        {messages.length > 0 && answer === null && (
          <IconButton icon={Trash2} label={t('assistant.clear')} onClick={clear} />
        )}
        <IconButton icon={X} label={t('common.close')} onClick={onClose} />
      </header>
      <div className="assistant__messages">
        {messages.length === 0 && (
          <div className="stack">
            <p className="muted">{t('assistant.intro')}</p>
            {ideas.map((idea) => (
              <Button key={idea} className="idea" onClick={() => ask(idea)}>
                {idea}
              </Button>
            ))}
          </div>
        )}
        {messages.map((message, index) => (
          <div key={index} className={`message message--${message.speaker}`}>
            {message.text}
          </div>
        ))}
        {answer !== null && (
          <div className="message message--assistant" aria-busy>
            {answer || <span className="muted">{t('ai.thinking')}</span>}
          </div>
        )}
        <div ref={end} />
      </div>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void ask(question);
        }}
      >
        <textarea
          className="input"
          rows={3}
          value={question}
          placeholder={t('assistant.placeholder')}
          aria-label={t('assistant.placeholder')}
          onChange={(event) => setQuestion(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
              event.preventDefault();
              event.currentTarget.form?.requestSubmit();
            }
          }}
        />
        {answer === null ? (
          <Button type="submit" tone="primary" icon={SendHorizontal} disabled={!question.trim()}>
            {t('assistant.send')}
          </Button>
        ) : (
          <Button icon={Square} onClick={stop}>
            {t('assistant.stop')}
          </Button>
        )}
      </form>
    </aside>
  );
}
