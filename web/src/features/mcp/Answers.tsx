import type { Answers as Given, McpSetting } from '../../api/mcp';
import { useI18n } from '../../i18n';
import { answerTo } from '../../lib/mcp';
import { useKit } from '../../parts/kit';

/** So many optional ones are shown without unfolding them. */
const FEW = 3;

interface Props {
  settings: McpSetting[];
  typed: Given;
  onFill: (id: string, answer: string) => void;
}

/** A field for everything an entry asks for. What is needed comes first. */
export function Answers({ settings, typed, onFill }: Props) {
  const { t } = useI18n();
  const { Disclose } = useKit();
  const needed = settings.filter((setting) => setting.required);
  const optional = settings.filter((setting) => !setting.required);
  const one = (setting: McpSetting) => (
    <Answer key={setting.id} setting={setting} answer={answerTo(setting, typed)} onFill={(answer) => onFill(setting.id, answer)} />
  );
  return (
    <>
      {needed.map(one)}
      {optional.length <= FEW ? optional.map(one) : <Disclose summary={t('mcp.more_settings', { count: optional.length })}>{optional.map(one)}</Disclose>}
    </>
  );
}

function Answer({ setting, answer, onFill }: { setting: McpSetting; answer: string; onFill: (answer: string) => void }) {
  const { t } = useI18n();
  const { Field, names } = useKit();
  const { name, about, required, secret, choices } = setting;
  const hint = (about || secret) && (
    <>
      {about && <span lang="en">{about} </span>}
      {secret && t('mcp.key_kept')}
    </>
  );
  return (
    <Field label={t(required ? 'mcp.required' : 'mcp.optional', { name })} hint={hint || undefined}>
      {choices.length > 0 ? (
        <select className={names.input} value={answer} required={required} onChange={(event) => onFill(event.target.value)}>
          <option value="">{t('mcp.not_chosen')}</option>
          {choices.map((choice) => (
            <option key={choice}>{choice}</option>
          ))}
        </select>
      ) : (
        <input
          className={names.input}
          type={secret ? 'password' : 'text'}
          autoComplete="off"
          spellCheck={false}
          required={required}
          value={answer}
          onChange={(event) => onFill(event.target.value)}
        />
      )}
    </Field>
  );
}
