// Stands on its own and comes first, because the rest may be what is missing.
// Chrome breaks off whatever is loading when the network changes, even if it
// comes from this computer. Then the page loads again by itself. If that does
// not help, it says so instead of staying empty.
// `src/main.tsx` sends "owo-start": without a reason once the window is there.
(function () {
  var KEY = 'owo-start-tries';
  var WAITS = [300, 1500];
  var TEXTS = {
    'zh-CN': {
      title: '界面没有加载出来',
      text: '多半是网络刚好变了一下，加载被中断了。你的仓库不受影响。如果一直这样，退出程序再打开。',
      again: '重新加载',
    },
    en: {
      title: 'The interface did not load',
      text: 'Most likely the network changed at that moment and broke off the loading. Your repositories are not affected. If it stays like this, quit the program and open it again.',
      again: 'Load again',
    },
    de: {
      title: 'Die Oberfläche wurde nicht geladen',
      text: 'Wahrscheinlich hat sich in dem Moment das Netzwerk geändert und das Laden abgebrochen. Deine Repositorys sind nicht betroffen. Wenn es so bleibt, beende das Programm und öffne es neu.',
      again: 'Neu laden',
    },
  };
  // The same as in `src/glass/styles/tokens.css`, which may be missing, too.
  var COLOURS = {
    light: { back: '#f5f5f7', ink: '#1d1d1f', quiet: '#5a5a60' },
    dark: { back: '#23252d', ink: '#f5f5f7', quiet: '#bcbfc9' },
  };
  var BUTTON = { back: '#1e6ef4', ink: '#fff' };
  var over = false;

  function tries() {
    try {
      return Number(sessionStorage.getItem(KEY)) || 0;
    } catch (error) {
      // Nobody can count, so it would never end.
      return WAITS.length;
    }
  }
  function remember(count) {
    try {
      sessionStorage.setItem(KEY, String(count));
    } catch (error) {
      // See above.
    }
  }

  function add(parent, name, text, style) {
    var element = document.createElement(name);
    if (text) element.textContent = text;
    Object.assign(element.style, style);
    return parent.appendChild(element);
  }

  function show(reason) {
    if (!document.body) {
      return addEventListener('DOMContentLoaded', function () {
        show(reason);
      });
    }
    var root = document.documentElement;
    var language = (navigator.languages || []).map(function (tag) {
      return tag.slice(0, 2) === 'zh' ? 'zh-CN' : tag.slice(0, 2);
    }).find(function (tag) {
      return TEXTS[tag];
    }) || 'en';
    var words = TEXTS[language];
    var colours = COLOURS[root.dataset.theme] || COLOURS.light;
    root.lang = language;
    // The styles of the interface may be there and make room for it.
    document.body.replaceChildren();
    Object.assign(document.body.style, { margin: '0', background: colours.back, color: colours.ink });
    // The window of the desktop has its own strip along the top.
    if (window.owoDesktop) {
      window.owoDesktop.setColours({ background: colours.back, symbols: colours.ink });
      add(document.body, 'div', '', { position: 'fixed', inset: '0 0 auto', height: '36px' })
        .style.setProperty('-webkit-app-region', 'drag');
    }
    var main = add(document.body, 'main', '', {
      boxSizing: 'border-box', minHeight: '100vh', maxWidth: '30rem', margin: '0 auto', padding: '3rem 1.5rem',
      display: 'flex', flexDirection: 'column', alignItems: 'flex-start', justifyContent: 'center', gap: '1rem',
      font: '1rem/1.6 system-ui, sans-serif',
    });
    add(main, 'h1', words.title, { margin: '0', fontSize: '1.375rem', lineHeight: '1.3' });
    add(main, 'p', words.text, { margin: '0' });
    var button = add(main, 'button', words.again, {
      minHeight: '2.75rem', padding: '0 1.25rem', border: '0', borderRadius: '999px', cursor: 'pointer',
      font: 'inherit', fontWeight: '600', background: BUTTON.back, color: BUTTON.ink,
    });
    button.addEventListener('click', function () {
      remember(0);
      location.reload();
    });
    add(main, 'p', reason, { margin: '0', fontSize: '.8125rem', color: colours.quiet, overflowWrap: 'anywhere' });
    button.focus();
  }

  function failed(reason) {
    if (over) return;
    over = true;
    var count = tries();
    if (count >= WAITS.length) return show(reason);
    remember(count + 1);
    setTimeout(function () {
      location.reload();
    }, WAITS[count]);
  }

  // Such errors do not bubble. Without the theme, the program still works.
  addEventListener('error', function (event) {
    var part = event.target;
    if (part instanceof HTMLScriptElement && part.type === 'module') failed(part.src);
  }, true);
  addEventListener('owo-start', function (event) {
    if (event.detail) return failed(event.detail);
    over = true;
    remember(0);
  });
})();
