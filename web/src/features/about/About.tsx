import { useState, type ReactNode } from 'react';
import { useI18n } from '../../i18n';
import { FULL_VERSION, SHOWN_NAME } from '../../lib/version';
import { DEVELOPER, REPOSITORY, useAbout, type Component } from '../../logic/about';
import { useShell } from '../../logic/shell';
import { useKit } from '../../parts/kit';
import { OutLink } from '../../parts/OutLink';
import { Star } from './Star';
import portrait from './developer.jpg';
import './about.css';

/** What this program is, who makes it, and what it is made of. */
export function About() {
  const { t } = useI18n();
  const { Button, Card, Disclose, Loading, Problem, names } = useKit();
  const { openSettings } = useShell();
  const { list, stack, license, readLicense } = useAbout();
  const short = REPOSITORY.replace('https://github.com/', '');
  return (
    <div className={`about ${names.stack}`}>
      <Card>
        <div className="about-head">
          <img src="/icon.svg" width={64} height={64} alt="" />
          <div>
            <h3 className="about-name">{SHOWN_NAME}</h3>
            <p className={names.muted}>{t('about.version', { version: FULL_VERSION })}</p>
          </div>
        </div>
        <p>{t('about.intro')}</p>
        <Star />
        <div className={names.row}>
          <Button kind="quiet" onClick={() => openSettings('feedback')}>{t('feedback.title')}</Button>
        </div>
        <Facts>
          <Fact label={t('about.repository')}>
            <OutLink href={REPOSITORY}>{short}</OutLink>
          </Fact>
          <Fact label={t('about.issues')}>
            <OutLink href={`${REPOSITORY}/issues`}>GitHub Issues</OutLink>
          </Fact>
          <Fact label={t('about.changes')}>
            <OutLink href={`${REPOSITORY}/blob/main/docs/CHANGELOG.md`}>CHANGELOG</OutLink>
          </Fact>
        </Facts>
      </Card>
      <Developer />
      <Card title={t('about.license')}>
        <p>
          <strong>GNU AGPL 3.0</strong> · Copyright 2026 OwOTeam
        </p>
        <ul className="about-points">
          {['may', 'must', 'keep', 'not', 'warranty'].map((point) => (
            <li key={point}>{t(`about.license_${point}`)}</li>
          ))}
        </ul>
        <Disclose summary={t('about.license_text')} onOpen={readLicense}>
          {license.data ? (
            <pre className={`${names.raw} about-text`} tabIndex={0} role="region" aria-label={t('about.license_text')}>
              {license.data}
            </pre>
          ) : license.error ? (
            <Problem error={license.error} onRetry={license.reload} />
          ) : (
            <Loading />
          )}
        </Disclose>
      </Card>
      <Card title={t('about.stack')}>
        <Facts>
          {stack.map(({ id, items }) => (
            <Fact key={id} label={t(`about.stack_${id}`)}>
              <ul className="about-stack">
                {items.map((item) => (
                  <li key={item.label}>
                    {item.label} {item.version && <span className={names.muted}>{item.version}</span>}
                  </li>
                ))}
              </ul>
            </Fact>
          ))}
        </Facts>
      </Card>
      <Card title={t('about.others')}>
        <p>{t('about.others_text')}</p>
        {list.data ? (
          <>
            <Components items={list.data.direct} title={t('about.direct', { count: list.data.direct.length })} />
            <Components items={list.data.indirect} title={t('about.indirect', { count: list.data.indirect.length })} />
          </>
        ) : (
          <Loading />
        )}
        <OutLink href={`${REPOSITORY}/blob/main/docs/THIRD_PARTY.md`}>{t('about.notices')}</OutLink>
      </Card>
    </div>
  );
}

function Developer() {
  const { t } = useI18n();
  const { Card, names } = useKit();
  const { name, login, motto, email, links, works } = DEVELOPER;
  return (
    <Card title={t('about.developer')}>
      <div className="about-head">
        <img className="about-portrait" src={portrait} width={64} height={64} alt={t('about.portrait', { name })} />
        <div>
          <h4>{name}</h4>
          <p className={names.muted}>
            {login} · <span lang="en">{motto}</span>
          </p>
        </div>
      </div>
      <p>{t('about.developer_text')}</p>
      <Facts>
        <Fact label={t('about.email')}>
          <OutLink href={`mailto:${email}`}>{email}</OutLink>
        </Fact>
        {links.map((link) => (
          <Fact key={link.id} label={t(`about.link_${link.id}`)}>
            <OutLink href={link.url}>{link.text}</OutLink>
          </Fact>
        ))}
      </Facts>
      <h4 className="about-more">{t('about.works')}</h4>
      <ul className="about-works">
        {works.map((work) => (
          <li key={work.id}>
            <OutLink href={work.url}>{work.name}</OutLink>
            <span className={names.muted}>{t(`about.work_${work.id}`)}</span>
          </li>
        ))}
      </ul>
    </Card>
  );
}

const Facts = ({ children }: { children: ReactNode }) => <dl className="about-facts">{children}</dl>;

function Fact({ label, children }: { label: string; children: ReactNode }) {
  const { names } = useKit();
  return (
    <div>
      <dt className={names.muted}>{label}</dt>
      <dd>{children}</dd>
    </div>
  );
}

function Components({ items, title }: { items: Component[]; title: string }) {
  const { Disclose, names } = useKit();
  // Hundreds of rows, which most people never open.
  const [open, setOpen] = useState(false);
  return (
    <Disclose summary={title} onOpen={() => setOpen(true)}>
      {open && (
        <ul className="about-components" aria-label={title}>
          {items.map((item) => (
            <li key={`${item.name} ${item.version}`}>
              <OutLink href={item.url}>{item.name}</OutLink>
              <span className={names.muted}>{item.version}</span>
              <span className={names.muted}>{item.license}</span>
            </li>
          ))}
        </ul>
      )}
    </Disclose>
  );
}
