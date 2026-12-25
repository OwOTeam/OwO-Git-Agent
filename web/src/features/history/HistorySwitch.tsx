import { useI18n } from '../../i18n';
import type { HistoryPart, HistoryParts } from '../../logic/historyParts';
import { useKit } from '../../parts/kit';
import './history.css';

/** Switches between the commits and the people, each with how many there are. */
export function HistorySwitch({ parts }: { parts: HistoryParts }) {
  const { t, number } = useI18n();
  const { Views } = useKit();
  const { shallow, commitCount = 0, peopleCount = 0 } = parts;
  const commits = { number: number(commitCount) };
  const people = { number: number(peopleCount) };
  return (
    <div className="history-switch">
      <Views
        label={t('tab.history')}
        value={parts.part}
        options={[
          {
            id: 'commits',
            label: (
              <Counted
                word={t('history.commits')}
                count={commitCount}
                shallow={shallow}
                spoken={shallow ? t('history.commits_at_least', commits) : t('history.commits_total', commits)}
              />
            ),
          },
          {
            id: 'people',
            label: (
              <Counted
                word={t('people.title')}
                count={peopleCount}
                shallow={shallow}
                spoken={shallow ? t('people.at_least', people) : t('people.total', people)}
              />
            ),
          },
        ]}
        onChange={(id) => parts.setPart(id as HistoryPart)}
      />
    </div>
  );
}

interface CountedProps {
  word: string;
  /** 0 as long as it is not known. */
  count: number;
  shallow: boolean;
  /** The word and the number as somebody would say them. */
  spoken: string;
}

function Counted({ word, count, shallow, spoken }: CountedProps) {
  const { t, number, compact } = useI18n();
  if (count === 0) return word;
  return (
    <span className="counted" title={shallow ? t('history.shallow') : undefined}>
      <span aria-hidden>
        {word}{' '}
        {shallow ? (
          // Never shortened: that rounds up, and then "at least" would be wrong.
          <span className="counted__number">≥ {number(count)}</span>
        ) : (
          <>
            <span className="counted__number counted__number--full">{number(count)}</span>
            <span className="counted__number counted__number--short">{compact(count)}</span>
          </>
        )}
      </span>
      <span className="visually-hidden sr">{spoken}</span>
    </span>
  );
}
