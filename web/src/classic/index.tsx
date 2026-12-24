import type { InterfaceParts } from '../logic/Root';
import './styles/tokens.css';
import './styles/base.css';
import './styles/shell.css';
import './styles/views.css';
import '../features/preview/preview.css';
import '../features/work.css';
import './styles/preview.css';
import './styles/board.css';
import { FullProblem, SignedOut } from './components/ui';
import { Main } from './Main';
import '../parts/parts.css';

/** OwO style: flat, bordered surfaces. Rules: `docs/DESIGN.md`, section 7. */
const parts: InterfaceParts = { Main, SignedOut, Problem: FullProblem };
export default parts;
