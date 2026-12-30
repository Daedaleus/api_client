// Implements `XmlElement` of `api/shared-api.d.ts`: reads XML into a tree of
// elements. Runs before `prelude.js`, which takes `__parseXml`.
(() => {
  const ENTITIES = { lt: '<', gt: '>', amp: '&', quot: '"', apos: "'" };
  const TAG = /<([^\s\/>=]+)((?:\s+[^\s=\/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>/y;
  const ATTRIBUTE = /([^\s=\/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g;
  /** Parts of a path: a name or `*`, an attribute, and a position. */
  const STEP = /^([^\s\[\]@]+)(?:\[(\d+)\])?$/;

  const local = (name) => name.slice(name.indexOf(':') + 1);
  const decoded = (text) =>
    text.replace(/&(?:#x([\da-f]+)|#(\d+)|(\w+));/gi, (all, hex, decimal, name) => {
      if (name !== undefined) return ENTITIES[name] ?? all;
      const code = hex === undefined ? Number(decimal) : parseInt(hex, 16);
      return code <= 0x10ffff ? String.fromCodePoint(code) : all;
    });
  const problem = (what, at) => new SyntaxError(`The body is no valid XML: ${what} at ${at}`);

  /** The elements a path finds, seen from the elements `from`. */
  const search = (from, path) => {
    let found = from;
    // `//a` is an empty step before `a`: anywhere below.
    let anywhere = false;
    for (const step of path.split('/')) {
      if (step === '') {
        anywhere = true;
        continue;
      }
      const match = STEP.exec(step);
      if (!match) throw new SyntaxError(`Not a path to elements: "${path}"`);
      const [, wanted, position] = match;
      const name = local(wanted);
      const next = new Set();
      const pending = [...found].reverse();
      while (pending.length > 0) {
        const { children } = pending.pop();
        const named = children.filter((child) => name === '*' || child.name === name);
        const chosen = position === undefined ? named : named.slice(position - 1, position);
        for (const child of chosen) next.add(child);
        if (anywhere) for (let i = children.length - 1; i >= 0; i--) pending.push(children[i]);
      }
      found = [...next];
      anywhere = false;
    }
    return found;
  };

  const element = (root, name, attributes) => {
    const children = [];
    /** Text and elements in their order. */
    const content = [];
    const start = (path) => {
      if (!path.startsWith('/')) return [[self], path];
      return [[root], path.slice(1)];
    };
    const self = {
      name: local(name),
      children,
      get text() {
        let text = '';
        const pending = [...content].reverse();
        while (pending.length > 0) {
          const part = pending.pop();
          if (typeof part === 'string') text += part;
          else for (let i = part.length - 1; i >= 0; i--) pending.push(part[i]);
        }
        return text;
      },
      attribute: (wanted) =>
        attributes.find(([name]) => name === String(wanted) || local(name) === String(wanted))?.[1],
      find: (path) => search(...start(String(path)))[0],
      findAll: (path) => search(...start(String(path))),
      // For `log`: the element as text instead of its functions.
      toJSON: () => `<${name}> ${self.text.trim()}`,
    };
    return { self, content, children, name };
  };

  Object.defineProperty(globalThis, '__parseXml', {
    configurable: true,
    value: (text) => {
      const document = { children: [] };
      const open = [{ self: document, content: [], children: document.children, name: '' }];
      let at = text.charCodeAt(0) === 0xfeff ? 1 : 0;
      const after = (end, what) => {
        const found = text.indexOf(end, at);
        if (found < 0) throw problem(`${what} without end`, at);
        return found;
      };
      const addText = (part) => {
        if (part === '') return;
        if (open.length > 1) open.at(-1).content.push(part);
        else if (part.trim() !== '') throw problem('text outside the root element', at);
      };
      while (at < text.length) {
        if (text[at] !== '<') {
          const next = text.indexOf('<', at);
          const end = next < 0 ? text.length : next;
          addText(decoded(text.slice(at, end)));
          at = end;
        } else if (text.startsWith('<!--', at)) {
          at = after('-->', 'a comment') + 3;
        } else if (text.startsWith('<![CDATA[', at)) {
          const end = after(']]>', 'CDATA');
          addText(text.slice(at + 9, end));
          at = end + 3;
        } else if (text.startsWith('<?', at)) {
          at = after('?>', 'an instruction') + 2;
        } else if (text.startsWith('<!', at)) {
          throw problem('a document type, which is not supported,', at);
        } else if (text.startsWith('</', at)) {
          const end = after('>', 'a tag');
          const name = text.slice(at + 2, end).trim();
          if (open.length < 2 || open.at(-1).name !== name) {
            throw problem(`unexpected </${name}>`, at);
          }
          open.pop();
          at = end + 1;
        } else {
          TAG.lastIndex = at;
          const tag = TAG.exec(text);
          if (!tag) throw problem('a broken tag', at);
          if (open.length === 1 && document.children.length > 0) {
            throw problem('a second root element', at);
          }
          const attributes = [...tag[2].matchAll(ATTRIBUTE)].map(([, name, double, single]) => [
            name,
            decoded(double ?? single),
          ]);
          const added = element(document, tag[1], attributes);
          open.at(-1).children.push(added.self);
          open.at(-1).content.push(added.content);
          if (tag[3] === '') open.push(added);
          at = TAG.lastIndex;
        }
      }
      if (open.length > 1) throw problem(`<${open.at(-1).name}> without end`, at);
      if (document.children.length === 0) throw problem('no element', at);
      return document.children[0];
    },
  });
})();
