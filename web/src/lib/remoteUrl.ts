/** The page of a repository on GitHub, for a remote in any of the usual spellings. `null` for other places. */
export function gitHubPage(remote: string): string | null {
  const found = /^(?:https?:\/\/(?:[^@/]+@)?|ssh:\/\/git@|git@)github\.com[/:]([\w.-]+)\/([\w.-]+?)(?:\.git)?\/?$/i.exec(remote.trim());
  return found && `https://github.com/${found[1]}/${found[2]}`;
}
