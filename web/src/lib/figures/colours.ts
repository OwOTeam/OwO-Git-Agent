/** What an interface looks like at the moment, for a drawing that has to fit in. */
export interface Look {
  ink: string;
  muted: string;
  control: string;
  ground: string;
  accent: string;
  danger: string;
  /** To tell things apart, without a meaning. */
  lanes: string[];
  font: string;
}

/** `rgb(1, 2, 3)` or `color(srgb 0.1 0.2 0.3)`, as browsers report colours. */
export function toHex(colour: string): string {
  const most = colour.startsWith('color(') ? 255 : 1;
  const numbers = (colour.replace(/^color\(srgb/, '').match(/[\d.]+/g) ?? []).slice(0, 3).map(Number);
  return `#${[0, 1, 2].map((at) => Math.round((numbers[at] ?? 0) * most).toString(16).padStart(2, '0')).join('')}`;
}

/** Reads the colours that hold at the place of an element. */
export function lookOf(element: Element): Look {
  const style = getComputedStyle(element);
  const read = (name: string) => style.getPropertyValue(`--v-${name}`).trim();
  // Some are mixed out of others. Only the browser can tell what comes out.
  const probe = document.createElement('span');
  element.append(probe);
  const colour = (value: string) => {
    probe.style.color = value;
    return toHex(getComputedStyle(probe).color);
  };
  const [ink, muted, control, ground, accent, danger] = ['ink', 'muted', 'control', 'ground', 'link', 'del'].map((name) =>
    colour(read(name)),
  ) as [string, string, string, string, string, string];
  const lanes = read('lanes').split(/\s+/).map(colour);
  probe.remove();
  // As it is written: what the browser makes of `system-ui` is another font inside a picture.
  return { ink, muted, control, ground, accent, danger, lanes, font: read('sans') };
}

const parts = (colour: string) => [1, 3, 5].map((at) => Number.parseInt(colour.slice(at, at + 2), 16));

/** `share` of the first colour in the second one, both as `#rrggbb`. */
export function mix(one: string, other: string, share: number): string {
  const ground = parts(other);
  return `#${parts(one)
    .map((value, at) => Math.round(value * share + ground[at]! * (1 - share)).toString(16).padStart(2, '0'))
    .join('')}`;
}

/** The same colour under several names that end in a number. */
const numbered = (names: string[], count: number, colour: (at: number) => string) =>
  Object.fromEntries(names.flatMap((name) => Array.from({ length: count }, (_, at) => [`${name}${at}`, colour(at)])));

/**
 * The names are those of Mermaid. Most of a drawing is quiet, as the interface
 * is; only where parts have to be told apart do they get colours.
 */
export function themeFor({ ink, muted, control, ground, accent, danger, lanes }: Look): Record<string, unknown> {
  const lane = (at: number) => lanes[at % lanes.length]!;
  const soft = (at: number) => mix(lane(at), ground, 0.28);
  const fill = mix(accent, ground, 0.1);
  const quiet = mix(ink, ground, 0.07);
  const faint = mix(ink, ground, 0.03);
  const dark = parts(ground).reduce((sum, value) => sum + value, 0) < 384;
  return {
    darkMode: dark,
    background: ground,
    ...{ primaryColor: fill, secondaryColor: quiet, tertiaryColor: faint, mainBkg: fill },
    ...{ primaryBorderColor: accent, secondaryBorderColor: control, tertiaryBorderColor: control, nodeBorder: accent },
    ...{ primaryTextColor: ink, secondaryTextColor: ink, tertiaryTextColor: ink, textColor: ink, titleColor: ink, nodeTextColor: ink },
    ...{ lineColor: muted, arrowheadColor: muted, clusterBkg: faint, clusterBorder: control, edgeLabelBackground: ground },
    ...{ noteBkgColor: quiet, noteBorderColor: control, noteTextColor: ink, labelTextColor: ink, loopTextColor: ink },
    ...{ actorLineColor: control, signalColor: muted, signalTextColor: ink, activationBkgColor: quiet, activationBorderColor: control },
    ...{ rowOdd: ground, rowEven: faint, erMarkerFill: ground },
    // Plans
    ...{ sectionBkgColor: quiet, altSectionBkgColor: ground, sectionBkgColor2: quiet, gridColor: control, todayLineColor: danger },
    ...{ taskBkgColor: fill, taskBorderColor: accent, taskTextColor: ink, taskTextOutsideColor: ink, taskTextLightColor: ink, taskTextDarkColor: ink },
    ...{ activeTaskBkgColor: mix(accent, ground, 0.3), activeTaskBorderColor: accent, doneTaskBkgColor: quiet, doneTaskBorderColor: control },
    ...{ critBkgColor: mix(danger, ground, 0.2), critBorderColor: danger },
    // Parts that are told apart
    ...numbered(['cScale', 'fillType'], 12, soft),
    ...numbered(['cScalePeer', 'cScaleInv'], 12, lane),
    ...numbered(['cScaleLabel'], 12, () => ink),
    // These are written on the full colour.
    ...numbered(['gitBranchLabel'], 8, () => ground),
    ...numbered(['git', 'gitInv'], 8, lane),
    ...numbered(['pie'], 13, (at) => soft(at + 11)),
    ...{ scaleLabelColor: ink, pieTitleTextColor: ink, pieSectionTextColor: ink, pieLegendTextColor: ink, pieStrokeColor: ground, pieOuterStrokeColor: control, pieOpacity: 1 },
    ...{ commitLabelColor: ink, commitLabelBackground: quiet, tagLabelColor: ink, tagLabelBackground: fill, tagLabelBorder: accent },
    ...{ quadrant1Fill: fill, quadrant2Fill: faint, quadrant3Fill: ground, quadrant4Fill: faint, quadrantPointFill: accent },
    xyChart: { backgroundColor: ground, plotColorPalette: lanes.join(', ') },
    ...{ strokeWidth: 1, dropShadow: 'none', fontSize: '14px' },
  };
}
