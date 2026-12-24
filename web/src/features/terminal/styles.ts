/** Colours of single letters come as text of a `style` attribute, too. */
function withStyles(element: HTMLElement): HTMLElement {
  const setAttribute = element.setAttribute.bind(element);
  element.setAttribute = (name, value) => {
    if (name === 'style') element.style.cssText = value;
    else setAttribute(name, value);
  };
  return element;
}

/**
 * The terminal library writes its measures into `<style>` elements, which the
 * rules of the page forbid for good reasons (docs/DESIGN.md, 5.3). It accepts
 * another document, so it gets one whose `<style>` elements put their text into
 * a style sheet object. Those are allowed, because no text of a page or a file
 * can create one.
 */
export function documentWithoutStyles() {
  const sheets: CSSStyleSheet[] = [];
  const createStyle = () => {
    const holder = document.createElement('span');
    holder.hidden = true;
    const sheet = new CSSStyleSheet();
    sheets.push(sheet);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    Object.defineProperty(holder, 'textContent', {
      get: () => '',
      set: (text: string) => sheet.replaceSync(text),
    });
    return holder;
  };
  const substitute = new Proxy(document, {
    get(target, name) {
      if (name === 'createElement') {
        return (tag: string, options?: ElementCreationOptions) =>
          tag === 'style' ? createStyle() : withStyles(target.createElement(tag, options));
      }
      const value = Reflect.get(target, name, target);
      return typeof value === 'function' ? value.bind(target) : value;
    },
  });
  return {
    document: substitute,
    remove: () => {
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((sheet) => !sheets.includes(sheet));
    },
  };
}

interface Insides {
  _core?: { _renderService?: { _renderer?: { value?: { _rowFactory?: { _document: Document } } } } };
}

/**
 * The part that builds the rows takes the page itself, whatever the option
 * says. The version of the library is fixed, and a test looks for the colours.
 */
export function giveRows(terminal: object, substitute: Document) {
  const rows = (terminal as Insides)._core?._renderService?._renderer?.value?._rowFactory;
  if (rows) rows._document = substitute;
}
