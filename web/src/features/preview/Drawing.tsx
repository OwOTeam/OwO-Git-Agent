import { Copy, Maximize2, RefreshCw, TriangleAlert } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from 'react';
import { useI18n } from '../../i18n';
import { lookOf, type Look } from '../../lib/figures/colours';
import { diagrams, type Drawing as Drawn } from '../../lib/figures/drawn';
import { isFlaw, type Flaw } from '../../lib/figures/flaw';
import { useCopy } from '../../logic/copy';
import { useLargeView } from '../../logic/largeView';
import { useKit } from '../../parts/kit';
import { useMore } from '../../parts/useMore';
import { useNear } from '../../parts/useNear';
import { useColourChange } from './figures';
import { useFlawText } from './flawText';

/** Longer ones take a while, and nobody can read them at a glance. They are drawn when somebody asks. */
const LARGE = 10_000;
/** Whoever types pauses for a moment. Before that, half a word would count as a mistake. */
const PAUSE = 400;

/** A diagram that is too wide shrinks as long as its smallest letters are this high on the screen, in pixels. */
const READABLE = 11;

/** The colours around an element, now and after every change. */
function useLook(box: RefObject<HTMLElement | null>) {
  const [look, setLook] = useState<Look>();
  const read = () => setLook(lookOf(box.current!));
  useLayoutEffect(read, []);
  useColourChange(read);
  return look;
}

/** Until a picture can be shown at once. Otherwise its place is empty for a moment. */
async function loaded(address: string) {
  const image = new Image();
  image.src = address;
  await image.decode().catch(() => undefined);
}

/** The newest drawing there is. It is only made if it is `wanted`. `again` tries once more. */
function useDrawn(text: string, look: Look | undefined, wanted: boolean) {
  const [last, setLast] = useState<Drawn | Flaw>();
  const [round, setRound] = useState(0);
  const known = look && diagrams.known({ text, look });
  const before = useRef(text);
  useEffect(() => {
    if (!look) return;
    const typing = before.current !== text;
    before.current = text;
    const found = diagrams.known({ text, look });
    if (found) return setLast(found);
    if (!wanted) return;
    const gone = new AbortController();
    const ask = async () => {
      const made = await diagrams.draw({ text, look }, gone.signal);
      if (!isFlaw(made)) await loaded(made.address);
      if (!gone.signal.aborted) setLast(made);
    };
    const timer = setTimeout(() => void ask(), typing ? PAUSE : 0);
    return () => {
      clearTimeout(timer);
      gone.abort();
    };
  }, [text, look, wanted, round]);
  const again = () => {
    if (look) diagrams.forget({ text, look });
    setLast(undefined);
    setRound(round + 1);
  };
  return { drawn: known ?? last, again };
}

interface Props {
  text: string;
  /** The same as it stands in the page, with marks where it is different from the other version. */
  source: HTMLElement;
  changed: boolean;
}

/** A diagram that was written as text. */
export default function Drawing({ text, source, changed }: Props) {
  const { t } = useI18n();
  const { Button, Disclose, IconButton, Loading } = useKit();
  const { open } = useLargeView();
  const copy = useCopy();
  const flawText = useFlawText();
  const box = useRef<HTMLElement>(null);
  const near = useNear(box);
  const look = useLook(box);
  const [asked, setAsked] = useState(false);
  const held = text.length > LARGE && !asked;
  const { drawn, again } = useDrawn(text, held ? undefined : look, near);
  const sight = useMore<HTMLDivElement>(drawn);
  const written = <Written source={source} />;
  const copyIt = () => void copy(text.trimEnd(), t('figure.copied'));

  if (held || (drawn && isFlaw(drawn))) {
    const retry = drawn && isFlaw(drawn) && (drawn.reason === 'slow' || drawn.reason === 'missing');
    return (
      <figure className="figure" ref={box}>
        <p className="figure-note" data-calm={held || undefined}>
          {!held && <TriangleAlert aria-hidden />}
          <span>{held ? t('figure.held') : flawText('diagram', drawn as Flaw)}</span>
        </p>
        {written}
        <div className="figure__do">
          {held && <Button onClick={() => setAsked(true)}>{t('figure.draw')}</Button>}
          {retry && <Button icon={RefreshCw} onClick={again}>{t('common.try_again')}</Button>}
          {retry && drawn.reason === 'missing' && <Button onClick={() => location.reload()}>{t('menu.reload')}</Button>}
          <Button icon={Copy} onClick={copyIt}>
            {t('figure.copy')}
          </Button>
        </div>
      </figure>
    );
  }
  if (!drawn) {
    return (
      <figure className="figure figure--waiting" ref={box}>
        <Loading label={t('figure.drawing')} />
      </figure>
    );
  }
  const { address, width, height, words, letters } = drawn as Drawn;
  const sizes = { '--wide': `${width}px`, '--least': Math.min(1, READABLE / letters) } as CSSProperties;
  const name = t('figure.name', { words });
  const enlarge = () => {
    const shot = { source: (drawn as Drawn).source, width: Math.round(width), height: Math.round(height) };
    open({ kind: 'picture', name: t('figure.title'), before: null, after: shot, side: 'after', paper: false });
  };
  return (
    <figure className="figure" ref={box}>
      <div className="sight sight--actual" ref={sight}>
        <button type="button" className="sight__open" title={t('preview.enlarge')} aria-label={t('preview.enlarge_name', { name })} onClick={enlarge}>
          <img src={address} width={width} height={height} alt={name} style={sizes} />
        </button>
      </div>
      <figcaption>
        {/* Two drawings do not say what is different. The marks in their source do. */}
        {changed ? written : <Disclose summary={t('figure.source')}>{written}</Disclose>}
        <span className="figure__tools">
          <IconButton icon={Copy} label={t('figure.copy')} onClick={copyIt} />
          <IconButton icon={Maximize2} label={t('preview.enlarge')} onClick={enlarge} />
        </span>
      </figcaption>
    </figure>
  );
}

function Written({ source }: { source: HTMLElement }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => box.current!.replaceChildren(source), [source]);
  return <div className="figure__source" ref={box} />;
}
