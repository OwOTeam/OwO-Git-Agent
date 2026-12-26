/** Somebody writes. Then the keys are theirs, and nothing may take the keyboard away. */
export function isWriting(): boolean {
  const at = document.activeElement;
  // The editor for code is in a root of its own.
  return !!at && (at.shadowRoot !== null || at.matches('textarea, [contenteditable], input:not([type=checkbox], [type=radio])'));
}
