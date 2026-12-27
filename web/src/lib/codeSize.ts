/** About two seconds of work. */
const MOST = 2_000_000;
/** Packed files consist of one endless line, which has to be drawn at once. */
const WIDEST = 50_000;

/** Such a text stays plain, and the interface says so. */
export const tooLong = (text: string, most = MOST) =>
  text.length > most || text.split('\n').some((line) => line.length > WIDEST);

/** While typing, each edit can paint the whole field again. */
export const WHILE_TYPING = 60_000;
