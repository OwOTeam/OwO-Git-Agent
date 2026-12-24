/** Pages of a wiki: a folder of the project, or the repository GitHub keeps. */

export type WikiPlace = 'project' | 'github';

export interface WikiPage {
  /** Inside the wiki. */
  path: string;
  title: string;
  kind: 'home' | 'page' | 'sidebar' | 'footer';
  format: 'markdown' | 'html';
}

export interface Wiki {
  place: WikiPlace;
  /** Inside the project. Empty for the repository itself. */
  folder: string;
  folders: string[];
  pages: WikiPage[];
  /** Files that are not committed yet, inside the wiki. */
  changed: string[];
  on_github: boolean;
  url: string | null;
  /** False if the wiki of GitHub was not fetched yet. */
  here: boolean;
  ahead: number;
  behind: number;
}
