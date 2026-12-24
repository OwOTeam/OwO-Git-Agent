import { useEffect, useRef, useState } from 'react';
import type { ChatMessage, Project } from '../api/types';
import { useI18n } from '../i18n';
import { useShell } from './shell';

/** Questions about the project. The model reads a snapshot and cannot act. */
export function useAssistant(project: Project) {
  const { t, language } = useI18n();
  const { assist, fail } = useShell();
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [question, setQuestion] = useState('');
  /** Text of the answer that is being written, or `null`. */
  const [answer, setAnswer] = useState<string | null>(null);
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), []);

  const ask = async (text: string) => {
    if (!text.trim() || answer !== null) return;
    const next: ChatMessage[] = [...messages, { speaker: 'user', text: text.trim() }];
    const controller = new AbortController();
    running.current = controller;
    setMessages(next);
    setQuestion('');
    setAnswer('');
    // Without an answer the question goes back into the field.
    const giveBack = () => {
      setMessages(messages);
      setQuestion(text);
    };
    try {
      const reply = await assist<string>(project, 'chat', { messages: next, language }, setAnswer, controller.signal);
      if (reply) setMessages([...next, { speaker: 'assistant', text: reply }]);
      else giveBack();
    } catch (error) {
      giveBack();
      fail(error);
    } finally {
      running.current = null;
      setAnswer(null);
    }
  };
  return {
    messages,
    question,
    setQuestion,
    answer,
    ask,
    stop: () => running.current?.abort(),
    clear: () => setMessages([]),
    ideas: ['summary', 'next', 'risk'].map((name) => t(`assistant.idea_${name}`)),
  };
}
