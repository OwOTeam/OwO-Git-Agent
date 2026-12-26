import type { InterfaceParts } from '../logic/Root';
import './styles/tokens.css';
import '../parts/selection.css';
import '../parts/scrollbars.css';
import './styles/base.css';
import './styles/shell.css';
import './styles/views.css';
import '../features/preview/preview.css';
import '../features/work.css';
import './styles/preview.css';
import './styles/board.css';
import { FullProblem, SignedOut } from './components/ui';
import { Main } from './Main';
import { WindowBar } from '../parts/WindowBar';
import '../parts/parts.css';
import '../parts/edges.css';

/** OwO style: flat, bordered surfaces. Rules: `docs/DESIGN.md`, section 7. */
const parts: InterfaceParts = { Main, SignedOut, Problem: FullProblem, WindowBar };
export default parts;
