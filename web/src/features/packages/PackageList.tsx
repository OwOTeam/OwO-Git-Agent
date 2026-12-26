import { ChevronDown, ChevronRight, SquareTerminal } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import type { Package, PackageKind } from '../../api/packages';
import { useI18n } from '../../i18n';
import { MANAGERS, nextStep, sentences, systemNames } from '../../lib/packages';
import { useKit } from '../../parts/kit';
import { Unfold } from '../../parts/Unfold';

const STEP = 100;

interface ListProps {
  label: string;
  packages: Package[];
  kind: PackageKind;
  /** Already said for the whole list. */
  noLicences: boolean;
  /** Before somebody asks for more. */
  first: number;
}

/** One line for every package. A click tells more about it. */
export function PackageList({ label, packages, kind, noLicences, first }: ListProps) {
  const { t, number } = useI18n();
  const { Button } = useKit();
  const [more, setMore] = useState(0);
  const [open, setOpen] = useState<string | null>(null);
  const shown = first + more;
  const rest = packages.length - shown;
  const next = nextStep(shown, packages.length, STEP) - shown;
  return (
    <>
      <ul className="package-list" aria-label={label}>
        {packages.slice(0, shown).map((one) => {
          const id = `${one.name} ${one.version} ${one.origin}`;
          const isOpen = open === id;
          return (
            <Line key={id} one={one} noLicences={noLicences} open={isOpen} onToggle={() => setOpen(isOpen ? null : id)}>
              <Details one={one} kind={kind} />
            </Line>
          );
        })}
      </ul>
      {rest > 0 && (
        <Button kind="quiet" onClick={() => setMore(more + STEP)}>
          {next === rest
            ? t('packages.show_all', { number: number(packages.length) })
            : t('packages.show_more', { number: number(next) })}
        </Button>
      )}
    </>
  );
}

interface LineProps {
  one: Package;
  noLicences: boolean;
  open: boolean;
  onToggle: () => void;
  children: ReactNode;
}

function Line({ one, noLicences, open, onToggle, children }: LineProps) {
  const { t } = useI18n();
  const { Tag, names } = useKit();
  const Fold = open ? ChevronDown : ChevronRight;
  const { only, except } = one.systems;
  const facts = [
    one.probable && t('packages.probable'),
    one.licence ?? (noLicences ? null : t('packages.licence_unknown')),
    one.only_dev && t('packages.only_dev'),
    only.length > 0 && t('packages.only_on', { systems: systemNames(only) }),
    except.length > 0 && t('packages.not_on', { systems: systemNames(except) }),
  ].filter(Boolean);
  return (
    <li>
      <button type="button" className="package" aria-expanded={open} onClick={onToggle}>
        <Fold size={16} aria-hidden />
        <span className="package__row">
          <span className="package__text">
            <span className="package__name">
              {/* A name in another direction of writing must not turn around what is beside it. */}
              <bdi>{one.name}</bdi>
              <span className="package__version">
                {one.version ??
                  (one.origin === 'sdk'
                    ? t('packages.version_sdk')
                    : one.asked.length
                      ? t('packages.version_wanted', { wanted: one.asked.join(', ') })
                      : t('packages.version_unknown'))}
              </span>
            </span>
            {facts.length > 0 && <span className={names.muted}>{facts.join(' · ')}</span>}
          </span>
          {one.script && <Tag icon={SquareTerminal}>{t('packages.script')}</Tag>}
        </span>
      </button>
      <Unfold>{open && children}</Unfold>
    </li>
  );
}

/** Whole sentences, also for what nobody knows. */
function Details({ one, kind }: { one: Package; kind: PackageKind }) {
  const { t } = useI18n();
  const manager = MANAGERS[kind];
  const said = (known: boolean | null, name: string) => t(`packages.${name}_${known === null ? 'unknown' : known ? 'yes' : 'no'}`);
  // Without a lock file, everything but the wish is unknown for the same reason.
  const isSdk = one.origin === 'sdk';
  const locked = one.version !== null || isSdk;
  const { only, except } = one.systems;
  return (
    <dl className="package-facts">
      <Fact name={t('packages.version')}>
        {sentences(
          one.version !== null
            ? t('packages.version_text', { version: one.version })
            : t(isSdk ? 'packages.version_sdk_text' : 'packages.version_unknown_text'),
          one.probable && t('packages.probable_text'),
          one.asked.length > 0 && t('packages.asked', { wanted: one.asked.join(', ') }),
        )}
      </Fact>
      <Fact name={t('packages.reason')}>
        {sentences(
          t(`packages.reason_${one.direct ? 'direct' : one.pinned ? 'pinned' : 'brought'}`),
          one.aliases.length > 0 && t('packages.alias', { names: one.aliases.join(', ') }),
        )}
      </Fact>
      <Fact name={t('packages.use')}>{said(one.only_dev, 'use')}</Fact>
      <Fact name={t('packages.licence')}>
        {one.licence ?? t(locked ? 'packages.licence_unknown_text' : 'packages.no_lock_text', { manager })}
      </Fact>
      <Fact name={t('packages.install')}>
        {one.script === null
          ? t(locked ? 'packages.install_unknown' : 'packages.no_lock_text', { manager })
          : said(one.script, 'install')}
      </Fact>
      {only.length + except.length > 0 && (
        <Fact name={t('packages.systems')}>
          {only.length > 0
            ? t('packages.only_on', { systems: systemNames(only) })
            : t('packages.not_on', { systems: systemNames(except) })}
        </Fact>
      )}
      {(one.origin === 'git' || one.origin === 'file') && (
        <Fact name={t('packages.origin')}>{t(`packages.origin_${one.origin}`)}</Fact>
      )}
    </dl>
  );
}

const Fact = ({ name, children }: { name: string; children: ReactNode }) => (
  <div>
    <dt>{name}</dt>
    <dd data-copyable>{children}</dd>
  </div>
);
