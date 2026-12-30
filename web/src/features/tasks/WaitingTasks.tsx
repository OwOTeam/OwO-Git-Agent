import { useI18n } from '../../i18n';
import './waitingTasks.css';

export function WaitingTasks({ count }: { count: number }) {
  const { number } = useI18n();
  return count > 0 ? <span className="waiting-tasks" aria-hidden="true">{number(count)}</span> : null;
}
