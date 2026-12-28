import { ArrowUp, History, Plus, Square } from 'lucide-react';
import { useEffect, useRef } from 'react';
import { CodeText } from '../../features/code';
import { WritingField } from '../../features/WritingField';
import { Answer } from '../../features/chats/Answer';
import { ChatList } from '../../features/chats/ChatList';
import { Looked } from '../../features/chats/Looked';
import { ModelButton, SourceLine } from '../../features/chats/ModelPicker';
import { Progress } from '../../features/chats/Progress';
import { useI18n } from '../../i18n';
import { useAssistant } from '../../logic/assistant';
import { Bar } from '../Bar';
import { useFrame } from '../frame';
import { Btn, Icon, IconBtn, Statement } from '../kit';

/** A conversation in place of the list. What is shown on the right stays. */
export function Ask() {
  const { t } = useI18n();
  const assistant = useAssistant(useFrame().project);
  const { messages, question, setQuestion, answer, ask, stop, start, ideas, listed, setListed, current, live } = assistant;
  const pane = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    const element = pane.current;
    if (element && messages.length) element.scrollTop = element.scrollHeight;
  }, [messages, answer, live]);
  return (
    <>
      <div className="pane scroll stack" ref={pane} role="region" aria-label={t('assistant.title')} tabIndex={0}>
        <div className="heading">
          <h2>{listed ? t('chats.title') : (current?.title ?? t('assistant.title'))}</h2>
          <span className="end">
            <IconBtn icon={Plus} label={t('chats.new')} disabled={answer !== null} onClick={start} />
            <IconBtn
              icon={History}
              label={t('chats.title')}
              aria-pressed={listed}
              disabled={answer !== null}
              onClick={() => setListed(!listed)}
            />
          </span>
        </div>
        {listed && <ChatList assistant={assistant} />}
        {!listed && messages.length === 0 && (
          <>
            <p className="muted">{t('assistant.intro')}</p>
            <div className="ideas">
              {ideas.map((idea) => (
                <Btn key={idea} onClick={() => ask(idea)}>
                  {idea}
                </Btn>
              ))}
            </div>
          </>
        )}
        {(listed ? [] : messages).map((message, index) =>
          message.speaker === 'user' ? (
            <p key={index} className="me">
              <CodeText text={message.text} />
            </p>
          ) : (
            <Statement key={index} from="inf">
              <Looked used={message.used} reasons={message.reasons} />
              <Answer text={message.text} />
              <SourceLine source={message.source} />
            </Statement>
          ),
        )}
        {answer && (
          <Statement from="inf">
            <Answer text={answer} />
          </Statement>
        )}
        <Progress assistant={assistant} />
      </div>
      <Bar height="--dock" className="dock">
        <form
          className="composer glass thick"
          onSubmit={(event) => {
            event.preventDefault();
            setListed(false);
            void ask(question);
          }}
        >
          <div className="inline">
            <WritingField
              ref={input}
              rows={1}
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
              <button
                type="submit"
                className="btn primary send"
                disabled={!question.trim()}
                aria-label={t('assistant.send')}
                title={t('assistant.send')}
              >
                <Icon of={ArrowUp} />
              </button>
            ) : (
              <Btn kind="caution" icon={Square} onClick={stop}>
                {t('assistant.stop')}
              </Btn>
            )}
          </div>
          <ModelButton project={assistant.project} disabled={answer !== null} />
        </form>
        <p className="hint">{t('assistant.caution')}</p>
      </Bar>
    </>
  );
}
