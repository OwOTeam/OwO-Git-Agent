import { useState } from 'react';
import type { Answer, Question } from './shell';

/** The state of a question while it is being answered. */
export function useQuestion(question: Question & { answer: (answer: Answer | null) => void }) {
  const [text, setText] = useState(question.input?.value ?? '');
  const [option, setOption] = useState(question.options?.[0]?.id ?? '');
  const ready = !question.input || question.input.optional || text.trim() !== '';
  return {
    text,
    setText,
    option,
    setOption,
    ready,
    agree: () => ready && question.answer({ text: text.trim(), option }),
    cancel: () => question.answer(null),
  };
}
