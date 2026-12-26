import type { InterfaceParts } from '../logic/Root';
import './styles/tokens.css';
import '../parts/selection.css';
import '../parts/scrollbars.css';
import './styles/base.css';
import './styles/shell.css';
import './styles/git.css';
import '../features/preview/preview.css';
import '../features/work.css';
import './styles/preview.css';
import './styles/board.css';
import { FullProblem, SignedOut } from './kit';
import { Main } from './Main';
import { WindowBar } from '../parts/WindowBar';
import '../parts/parts.css';
import '../parts/edges.css';

/** Apple style: floating controls over calm content. Rules: `docs/DESIGN.md`, section 7. */
const parts: InterfaceParts = { Main, SignedOut, Problem: FullProblem, WindowBar };
export default parts;
