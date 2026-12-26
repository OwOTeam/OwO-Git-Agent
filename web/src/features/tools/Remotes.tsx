import { Cloud, Pencil, Plus, RefreshCw, TextCursorInput, Trash2 } from 'lucide-react';
import { api } from '../../api/client';
import type { Project, Remote } from '../../api/types';
import { useI18n } from '../../i18n';
import { useChanged } from '../../lib/changed';
import { gitHubPage } from '../../lib/remoteUrl';
import { useResource } from '../../lib/useResource';
import { useGit } from '../../logic/git';
import { useKit } from '../../parts/kit';
import { GitHubLink } from '../../parts/OutLink';
import { Address } from '../Address';

/** Where a project is pushed to and pulled from. */
export function Remotes({ project }: { project: Project }) {
  const { t } = useI18n();
  const { Button, Card, Empty, Loading, Problem, names } = useKit();
  const git = useGit(project);
  const remotes = useResource(project.id, () => api.get<Remote[]>(`/projects/${project.id}/remotes`));
  useChanged(project.id, remotes.reload);
  if (remotes.error) return <Problem error={remotes.error} onRetry={remotes.reload} />;
  if (!remotes.data) return <Loading />;
  const add = (
    <Button
      icon={Plus}
      kind={remotes.data.length ? undefined : 'primary'}
      onClick={() => void git.addRemote(remotes.data!)}
    >
      {t('remote.add')}
    </Button>
  );
  if (!remotes.data.length) {
    return (
      <Empty icon={Cloud} title={t('remote.none')}>
        <p className={names.muted}>{t('remote.none_text')}</p>
        {add}
      </Empty>
    );
  }
  return (
    <>
      {remotes.data.map((remote) => (
        <Card
          key={remote.name}
          title={remote.name}
          mark={
            <Button icon={Trash2} kind="remove" onClick={() => void git.removeRemote(remote)}>
              {t('remote.remove')}
            </Button>
          }
        >
          <Address text={remote.url} label={t('hub.copy_address')} />
          {remote.push_url && (
            <p className={`${names.muted} break-anywhere`}>{t('remote.push_url', { url: remote.push_url })}</p>
          )}
          <div className={names.row}>
            <Button icon={Pencil} onClick={() => void git.changeRemote(remote)}>
              {t('remote.change')}
            </Button>
            <Button icon={TextCursorInput} onClick={() => void git.renameRemote(remote)}>
              {t('git.rename')}
            </Button>
            <Button icon={RefreshCw} busy={git.busy === 'prune'} onClick={() => void git.prune(remote)}>
              {t('remote.prune')}
            </Button>
            {gitHubPage(remote.url) && <GitHubLink href={gitHubPage(remote.url)!} label={t('hub.open_page')} />}
          </div>
        </Card>
      ))}
      <div className={names.row}>{add}</div>
    </>
  );
}
