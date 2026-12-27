import type { Program } from '../../api/types';
import './face.css';

const EYES: Record<Program, [number, number, number]> = { claude: [25, 39, 20], codex: [26, 38, 23], antigravity: [25, 39, 22] };

/**
 * One figure for each program, drawn for this one: a speech bubble with legs,
 * somebody in a box, and a balloon with a basket. They are no logos. The band has the colour of the desk.
 */
export function Face({ agent, asleep }: { agent: Program; asleep?: boolean }) {
  const [left, right, y] = EYES[agent];
  return (
    <svg className="desk-face" viewBox="0 0 64 64" aria-hidden>
      {agent === 'claude' ? (
        <>
          <rect data-of="body" x="19" y="36" width="26" height="23" rx="9" />
          <path data-of="body" d="M17 5h30a11 11 0 0 1 11 11v11a11 11 0 0 1-11 11H24.5L13.5 46.500 15 38A11 11 0 0 1 6 27V16A11 11 0 0 1 17 5z" />
          <path data-of="line" d="M28.500 27.500c2 2 5 2 7 0" />
          <rect data-of="band" x="19" y="42" width="26" height="6.500" rx="3" />
        </>
      ) : agent === 'antigravity' ? (
        <>
          <path data-of="string" d="M21 40l3.500 9M43 40l-3.500 9" />
          <path data-of="body" d="M32 4c14 0 22 9 22 19.500C54 35 43 43 32 43S10 35 10 23.500C10 13 18 4 32 4z" />
          <path data-of="line" d="M28.500 29.500c2 2 5 2 7 0" />
          <rect data-of="box" x="22" y="48.500" width="20" height="12" rx="3" />
          <rect data-of="band" x="22" y="52" width="20" height="5" />
        </>
      ) : (
        <>
          <path data-of="body" d="M32 7c10 0 16 8 16 19v8H16v-8C16 15 22 7 32 7z" />
          <path data-of="box" d="M11 32 3.500 38l4.500 5 5-4zM53 32l7.500 6-4.500 5-5-4z" />
          <rect data-of="box" x="9.500" y="32" width="45" height="27" rx="3" />
          <rect data-of="band" x="9.500" y="42" width="45" height="6.500" />
          <path data-of="body" d="M17 29.500h6.500V35a3.250 3.250 0 0 1-6.500 0zM40.500 29.500H47V35a3.250 3.250 0 0 1-6.500 0z" />
        </>
      )}
      {asleep ? (
        <path data-of="line" d={`M${left - 2.5} ${y}h5M${right - 2.5} ${y}h5`} />
      ) : (
        <>
          <ellipse data-of="eye" cx={left} cy={y} rx="2.500" ry="3.400" />
          <ellipse data-of="eye" cx={right} cy={y} rx="2.500" ry="3.400" />
        </>
      )}
    </svg>
  );
}
