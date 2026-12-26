import type { PackageGroup, PackageTrouble } from '../../api/packages';
import { ApiError } from '../../api/client';
import { useI18n } from '../../i18n';
import { LIMITS, MANAGERS, noLicences, type Hits } from '../../lib/packages';
import { useKit } from '../../parts/kit';
import { PackageList } from './PackageList';

/** Troubles that are said in other words here than elsewhere in the program. */
const OWN_WORDS = ['bad_path', 'too_large'];

interface Props {
  hits: Hits;
  /** Of the project, for a list that is right in its folder. */
  name: string;
  searching: boolean;
}

/** The packages of one part of the project: first the ones it asks for, then what they need. */
export function Group({ hits, name, searching }: Props) {
  const { t, number } = useI18n();
  const { Card, Disclose, Note, Tag, names } = useKit();
  const { group, direct, brought } = hits;
  const place = group.folder || name;
  const manager = MANAGERS[group.kind];
  // Two lists can be in the same folder.
  const both = `${place} (${manager})`;
  const quiet = noLicences(group);
  const nothing = !group.packages.length && !group.troubles.length;
  return (
    <Card title={place} mark={<Tag>{manager}</Tag>}>
      {group.troubles.map((trouble) => (
        <Note key={`${trouble.path} ${trouble.code} ${trouble.detail}`}>
          <Trouble trouble={trouble} />
        </Note>
      ))}
      {nothing && <p>{t('packages.zero')}</p>}
      {direct.length > 0 && (
        <section className="packages__part">
          <h3>{t('packages.direct', { count: direct.length, number: number(direct.length) })}</h3>
          <PackageList
            label={t('packages.direct_of', { place: both })}
            packages={direct}
            kind={group.kind}
            noLicences={quiet}
            first={searching ? 50 : 12}
          />
        </section>
      )}
      {brought.length > 0 && (
        <Disclose
          summary={t('packages.brought', { count: brought.length, number: number(brought.length) })}
          open={searching || undefined}
        >
          <PackageList
            label={t('packages.brought_of', { place: both })}
            packages={brought}
            kind={group.kind}
            noLicences={quiet}
            first={50}
          />
        </Disclose>
      )}
      {group.left_out > 0 && (
        <p className={names.muted}>{t('packages.left_out', { count: group.left_out, number: number(group.left_out) })}</p>
      )}
      {!searching && <About group={group} />}
    </Card>
  );
}

function Trouble({ trouble: { path, code, detail } }: { trouble: PackageTrouble }) {
  const { t, explain } = useI18n();
  return (
    <>
      <strong className="packages__files" data-copyable>
        {path}
      </strong>
      <br />
      {OWN_WORDS.includes(code) ? t(`packages.${code}`) : explain(new ApiError(code, detail))}
    </>
  );
}

/** Where the list comes from, and what it cannot tell. */
function About({ group }: { group: PackageGroup }) {
  const { t, number } = useI18n();
  const { Disclose, names } = useKit();
  const limits = LIMITS[group.kind];
  // Without exact versions, there is something else to say first.
  const isLocked = group.packages.some((one) => one.version !== null);
  return (
    <>
      {limits && isLocked && <p className={names.muted}>{t(limits, { manager: MANAGERS[group.kind] })}</p>}
      <Disclose summary={t('packages.about')}>
        <p>{t('packages.about_text')}</p>
        <ul className="packages__read">
          {group.files.map((file) => (
            <li key={file} className={names.mono}>
              {file}
            </li>
          ))}
        </ul>
        {group.own > 0 && <p>{t('packages.own', { count: group.own, number: number(group.own) })}</p>}
      </Disclose>
    </>
  );
}
