import { starPath } from '../../lib/starShape';
import { EDGE, HUG, SPARK_COUNT, STAR } from '../../lib/thanks';

const star = starPath(HUG.x, HUG.y, STAR);
const shine = `M${HUG.x - 6.5} ${HUG.y - 5.5} ${HUG.x - 3} ${HUG.y - 13}`;

/** In front of the star, so that the owl really holds it. */
const Wing = () => <path className="owl-wing" data-part="wing" d="M31 62C24 71 22.500 88 34 96C42.500 101.500 54 101.500 55.500 96.500C56.500 92 49 92 44.500 86.500C40 80 38 70 31 62Z" />;

/**
 * The owl of the logo (`public/icon.svg`), with the same measures. Only the
 * wings are other ones, because these can hold something. The parts that move
 * are named, and `lib/thanks.ts` says how. The star flies out of the picture.
 */
export function Owl() {
  return (
    <svg className="owl" viewBox={`0 0 128 ${EDGE}`}>
      <defs>
        <linearGradient id="owl-feathers" x1="0.2" y1="0" x2="0.8" y2="1">
          <stop offset="0" className="owl-light" />
          <stop offset="0.6" className="owl-middle" />
          <stop offset="1" className="owl-deep" />
        </linearGradient>
      </defs>
      {Array.from({ length: SPARK_COUNT }, (_, at) => (
        <path key={at} className="owl-star" data-part={`spark-${at}`} data-spark d={star} />
      ))}
      <g data-part="all">
        <g data-part="rise">
          <g className="owl-ears">
            <path d="M35 30 53 42 36 55Z" />
            <path d="M93 30 75 42 92 55Z" />
          </g>
          <ellipse cx="64" cy="68" rx="36" ry="40" fill="url(#owl-feathers)" />
          <circle className="owl-belly" cx="64" cy="90.500" r="16.500" />
          <g className="owl-branch">
            <path d="M57.500 84v13M71 87.500c0 5.500-13.500 3.500-13.500 9.500" />
            <circle cx="57.500" cy="82.500" r="3.800" />
            <circle cx="57.500" cy="99" r="3.800" />
            <circle cx="71" cy="85" r="3.800" />
          </g>
          <g className="owl-blush" data-part="blush">
            <ellipse cx="45" cy="74.500" rx="5.500" ry="2.800" />
            <ellipse cx="83" cy="74.500" rx="5.500" ry="2.800" />
          </g>
          <g className="owl-white">
            <circle cx="47.500" cy="56" r="14" />
            <circle cx="80.500" cy="56" r="14" />
          </g>
          <g data-part="look">
            <g className="owl-dark">
              <circle cx="49.500" cy="57.500" r="7.200" />
              <circle cx="78.500" cy="57.500" r="7.200" />
            </g>
            <g className="owl-white">
              <circle cx="51.800" cy="55" r="2.600" />
              <circle cx="80.800" cy="55" r="2.600" />
            </g>
          </g>
          <g data-part="lid">
            <g className="owl-lid">
              <circle cx="47.500" cy="56" r="14.600" />
              <circle cx="80.500" cy="56" r="14.600" />
            </g>
            <path className="owl-smile" d="M39 60Q47.500 50 56 60M72 60Q80.500 50 89 60" />
          </g>
          <path className="owl-beak" d="M59.500 64.500h9L64 73Z" />
          <g className="owl-belly">
            <ellipse cx="53" cy="110" rx="7" ry="3.500" />
            <ellipse cx="75" cy="110" rx="7" ry="3.500" />
          </g>
        </g>
        <g data-part="across">
          <g data-part="up">
            <g data-part="turn">
              <path className="owl-star" d={star} />
              <path className="owl-shine" d={shine} />
            </g>
          </g>
        </g>
        <g data-part="rise">
          <Wing />
          <g transform="matrix(-1 0 0 1 128 0)">
            <Wing />
          </g>
        </g>
      </g>
    </svg>
  );
}
