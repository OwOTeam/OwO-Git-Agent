import { WritingField } from './WritingField';
import type { useQuestion } from '../logic/question';
import type { Question } from '../logic/shell';
import { useKit } from '../parts/kit';
import { Groups } from './Groups';
import { ForecastView } from './rehearsal/ForecastView';

/** What has to be entered or chosen before a question can be answered. */
export function QuestionBody({ question, state }: { question: Question; state: ReturnType<typeof useQuestion> }) {
  const { Diff, Field, names } = useKit();
  const { input, options, detour } = question;
  const shared = {
    className: names.input,
    value: state.text,
    placeholder: input?.placeholder,
    spellCheck: false,
    'data-focus': '',
  };
  return (
    <>
      {question.diff && <Diff diff={question.diff} />}
      {question.groups && <Groups groups={question.groups} />}
      {question.forecast && (
        <ForecastView
          forecast={question.forecast}
          stashAction={question.stashAction}
          project={question.project}
          detour={
            detour && {
              label: detour.label,
              run: () => {
                state.cancel();
                detour.run();
              },
            }
          }
        />
      )}
      {input && (
        <Field label={input.label} hint={input.hint}>
          {input.lines ? (
            <WritingField {...shared} rows={input.lines} onChange={(event) => state.setText(event.target.value)} />
          ) : (
            <input
              {...shared}
              onChange={(event) => state.setText(event.target.value)}
              onFocus={(event) => event.target.select()}
            />
          )}
        </Field>
      )}
      {options && (
        <fieldset className="ways">
          <legend className="ways__title">{question.title}</legend>
          {options.map((option) => (
            <label key={option.id} className={names.check}>
              <input
                type="radio"
                name="way"
                checked={state.option === option.id}
                onChange={() => state.setOption(option.id)}
              />
              <span className="ways__text">
                <strong>{option.label}</strong>
                {option.hint && <span className={names.muted}>{option.hint}</span>}
              </span>
            </label>
          ))}
        </fieldset>
      )}
    </>
  );
}
