import { History, MessageCircle, Plus, SendHorizontal, Square } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { CodeText } from '../../features/code';
import { WritingField } from '../../features/WritingField';
import type { Project } from '../../api/types';
import { Answer } from '../../features/chats/Answer';
import { ChatList } from '../../features/chats/ChatList';
import { Looked } from '../../features/chats/Looked';
import { ModelButton, SourceLine } from '../../features/chats/ModelPicker';
import { Progress } from '../../features/chats/Progress';
import { useI18n } from '../../i18n';
import { useAssistant } from '../../logic/assistant';
import { CloseButton } from '../../parts/CloseButton';
import { Button, Claim, IconButton } from './ui';

export function Assistant({ project, onClose }: { project: Project; onClose: () => void }) {
  const { t } = useI18n();
  const assistant = useAssistant(project);
  const { messages, question, setQuestion, answer, ask, stop, start, ideas, listed, setListed, current, live } = assistant;
  const end = useRef<HTMLDivElement>(null);
  useEffect(() => {
    // Braces matter: newer browsers return a promise here, and React would
    // take it for a clean-up function.
    end.current?.scrollIntoView({ block: 'end' });
  }, [messages, answer, live]);

  return (
    <aside className="assistant" aria-label={t('assistant.title')}>
      <header>
        <h2>
          <MessageCircle size={18} aria-hidden />
          <span>{listed ? t('chats.title') : (current?.title ?? t('assistant.title'))}</span>
        </h2>
        <IconButton icon={Plus} label={t('chats.new')} disabled={answer !== null} onClick={start} />
        <IconButton
          icon={History}
          label={t('chats.title')}
          aria-pressed={listed}
          disabled={answer !== null}
          onClick={() => setListed(!listed)}
        />
        <CloseButton label={t('common.close')} onClick={onClose} />
      </header>
      <div className="assistant__messages" tabIndex={0} role="region" aria-label={t('assistant.short')}>
        {listed && <ChatList assistant={assistant} />}
        {!listed && messages.length === 0 && (
          <div className="stack">
            <p className="muted">{t('assistant.intro')}</p>
            {ideas.map((idea) => (
              <Button key={idea} className="idea" onClick={() => ask(idea)}>
                {idea}
              </Button>
            ))}
          </div>
        )}
        {(listed ? [] : messages).map((message, index) =>
          message.speaker === 'user' ? (
            <p key={index} className="message message--user">
              <CodeText text={message.text} />
            </p>
          ) : (
            <Claim key={index}>
              <Looked used={message.used} reasons={message.reasons} />
              <Answer text={message.text} />
              <SourceLine source={message.source} />
            </Claim>
          ),
        )}
        {answer && (
          <Claim busy>
            <Answer text={answer} />
          </Claim>
        )}
        <Progress assistant={assistant} />
        <div ref={end} />
      </div>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          setListed(false);
          void ask(question);
        }}
      >
        <WritingField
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
          <Button tone="caution" icon={Square} onClick={stop}>
            {t('assistant.stop')}
          </Button>
        )}
        <ModelButton project={project} disabled={answer !== null} />
      </form>
    </aside>
  );
}
