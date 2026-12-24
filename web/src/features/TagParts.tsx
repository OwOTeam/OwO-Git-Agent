import { PenLine, Trash2, Upload } from 'lucide-react';
import type { Project, Tag } from '../api/types';
import { useI18n } from '../i18n';
import { useShell } from '../logic/shell';
import { useProjectSigning } from '../logic/signing';
import type { Tags } from '../logic/tags';
import { useKit } from '../parts/kit';

/** Creates a tag and says before that, not after, if it will be unsigned. */
export function TagForm({ state }: { state: Tags }) {
  const { t } = useI18n();
  const { openSettings } = useShell();
  const { Button, Field, Note, names } = useKit();
  const loaded = state.signing !== undefined;
  return (
    <form
      className={names.stack}
      onSubmit={(event) => {
        event.preventDefault();
        void state.create();
      }}
    >
      <Field label={t('tag.name')} hint={t('tag.target')}>
        <input
          className={names.input}
          value={state.name}
          spellCheck={false}
          placeholder="v1.0.0"
          onChange={(event) => state.setName(event.target.value)}
        />
      </Field>
      <Field label={t('tag.message')} hint={t('tag.message_hint')}>
        <textarea
          className={names.input}
          rows={2}
          value={state.message}
          onChange={(event) => state.setMessage(event.target.value)}
        />
      </Field>
      <label className={names.check}>
        <input
          type="checkbox"
          checked={state.sign}
          disabled={!state.ready}
          onChange={(event) => state.setSign(event.target.checked)}
        />
        {t('tag.sign')}
      </label>
      {state.sign && state.canBecomeDefault && (
        <label className={names.check}>
          <input
            type="checkbox"
            checked={state.always}
            onChange={(event) => state.setAlways(event.target.checked)}
          />
          {t('tag.always_sign')}
        </label>
      )}
      {loaded && !state.sign && (
        <Note>
          {t('tag.unsigned_text')}{' '}
          {!state.ready && (
            <Button kind="quiet" onClick={() => openSettings('signing')}>
              {t('signing.open')}
            </Button>
          )}
        </Note>
      )}
      <div className={names.row}>
        <Button type="submit" busy={state.busy === 'create'} disabled={!state.name.trim() || !loaded}>
          {t(state.sign ? 'tag.create_signed' : 'tag.create')}
        </Button>
      </div>
    </form>
  );
}

export function TagPlaceLabel({ state, tag }: { state: Tags; tag: Tag }) {
  const { t } = useI18n();
  const { Tag: Label } = useKit();
  const place = state.place(tag);
  if (place === 'unknown') return null;
  return <Label tone={place === 'other' ? 'problem' : 'plain'}>{t(`tag.place_${place}`)}</Label>;
}

export function TagActions({ state, tag }: { state: Tags; tag: Tag }) {
  const { t } = useI18n();
  const { Button, names } = useKit();
  const { busy } = state;
  const place = state.place(tag);
  const named = (action: string) => t(action, { tag: tag.name });
  return (
    <div className={names.row}>
      {state.canSign(tag) && (
        <Button
          icon={PenLine}
          label={named('tag.sign_label')}
          busy={busy === `sign:${tag.name}`}
          onClick={() => state.signTag(tag)}
        >
          {t('tag.sign_now')}
        </Button>
      )}
      {state.canPush && place !== 'published' && (
        <Button
          icon={Upload}
          label={named('tag.push_label')}
          busy={busy === `push:${tag.name}`}
          onClick={() => state.push(tag)}
        >
          {t('tag.push')}
        </Button>
      )}
      <Button
        kind="remove"
        icon={Trash2}
        label={named('tag.delete_label')}
        busy={busy === `delete:${tag.name}`}
        onClick={() => state.remove(tag)}
      >
        {t('tag.delete')}
      </Button>
    </div>
  );
}

/** Next to "commit": only when the commit will not be signed. */
export function UnsignedHint({ project }: { project: Project }) {
  const { t } = useI18n();
  const { openSettings } = useShell();
  const { Button, names } = useKit();
  const { data, busy, turnOnHere } = useProjectSigning(project);
  if (!data || (data.sign_commits && data.ready)) return null;
  // The switches in the settings would not help here.
  if (data.own_settings && data.key) {
    return (
      <p className={`unsigned-hint ${names.muted}`}>
        {t('signing.own_settings')}{' '}
        <Button kind="quiet" busy={busy} onClick={() => void turnOnHere()}>
          {t('signing.turn_on_here')}
        </Button>
      </p>
    );
  }
  return (
    <p className={`unsigned-hint ${names.muted}`}>
      {t(data.sign_commits ? 'signing.commit_will_fail' : 'signing.commit_unsigned')}{' '}
      <Button kind="quiet" onClick={() => openSettings('signing')}>
        {t('signing.open')}
      </Button>
    </p>
  );
}
