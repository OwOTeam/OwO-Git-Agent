import type { Submodule } from '../../api/submodules';
import type { Project } from '../../api/types';
import { useI18n } from '../../i18n';
import { useSubmoduleAddress } from '../../logic/submoduleEdits';
import { useKit } from '../../parts/kit';
import { Offered, Server } from './parts';
import './submodules.css';

/** The address as it is, and next to it the one that it should be. */
export function SubmoduleAddress({ project, one }: { project: Project; one: Submodule }) {
  const { t } = useI18n();
  const { Button, Field, Note, Problem, Window, names } = useKit();
  const state = useSubmoduleAddress(project, one);
  return (
    <Window
      title={t('submodules.address_title', { path: one.path })}
      wide
      stays={state.busy}
      onClose={state.leave}
      footer={
        <>
          <Button onClick={state.leave}>{t('common.cancel')}</Button>
          <Button kind="primary" disabled={!state.ready} busy={state.busy} onClick={() => void state.save()}>
            {t('submodules.address_go')}
          </Button>
        </>
      }
    >
      <form
        className={names.stack}
        onSubmit={(event) => {
          event.preventDefault();
          if (state.ready && !state.busy) void state.save();
        }}
      >
        {state.changed && <Note>{t('submodules.changed')}</Note>}
        <div className="submodule-sides">
          <section>
            <h3>{t('submodules.address_now')}</h3>
            <p data-copyable>{one.declared}</p>
            {one.address && one.address.url !== one.declared && (
              <div className="submodule-from">
                <p>{t('submodules.leads_to')}</p>
                <Server address={one.address} elsewhere={false} />
              </div>
            )}
          </section>
          <section>
            <h3>{t('submodules.address_new')}</h3>
            <Field label={t('submodules.address')} hint={t('submodules.address_hint')}>
              <input
                data-focus
                className={names.input}
                value={state.url}
                spellCheck={false}
                autoComplete="off"
                onChange={(event) => state.setUrl(event.target.value)}
              />
            </Field>
            {state.error && <Problem error={state.error} onRetry={state.again} />}
            {state.same ? <Note>{t('submodules.address_same')}</Note> : <Offered offer={state.offer} />}
          </section>
        </div>
        <p className={names.muted}>{t('submodules.address_text')}</p>
        <button type="submit" hidden />
      </form>
    </Window>
  );
}
