// Runs before the first paint, so that a dark screen never flashes white.
// `src/lib/appearance.ts` uses the same keys and takes over afterwards.
(function () {
  var root = document.documentElement;
  var load = function (key) {
    try {
      return localStorage.getItem(key) || 'system';
    } catch (error) {
      // Storage can be blocked. The choice of the system is then the best guess.
      return 'system';
    }
  };
  var asks = function (query) {
    return matchMedia('(' + query + ')').matches;
  };
  var theme = load('owo-theme');
  var motion = load('owo-motion');
  root.dataset.theme = theme === 'system' ? (asks('prefers-color-scheme: dark') ? 'dark' : 'light') : theme;
  root.dataset.motion = motion === 'off' || (motion === 'system' && asks('prefers-reduced-motion: reduce')) ? 'off' : 'on';
  root.dataset.glass = motion === 'off' || asks('prefers-reduced-transparency: reduce') ? 'off' : 'on';
  var tint = load('owo-tint');
  if (/^\d{1,3}$/.test(tint)) root.style.setProperty('--tinted', Math.min(100, tint) / 100);
})();
