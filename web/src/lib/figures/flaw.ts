/** Why something could not be drawn. */
export interface Flaw {
  reason:
    | 'wrong'
    /** It ends before it is complete. */
    | 'unfinished'
    /** A diagram of a kind that is not known here. */
    | 'kind'
    | 'large'
    | 'slow'
    /** There is no room left on the page. */
    | 'many'
    /** The part of the program that draws did not arrive. */
    | 'missing';
  line?: number;
  /** What is written at the place of the mistake. */
  near?: string;
}

export const isFlaw = (value: object): value is Flaw => 'reason' in value;

/** The beginning of what is written at a place. */
export const excerpt = (text: string) => (/^\\[A-Za-z]+/.exec(text)?.[0] ?? text.split('\n')[0]!.slice(0, 24)).trim();
