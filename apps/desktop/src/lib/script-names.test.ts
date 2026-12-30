import { CompletionContext } from '@codemirror/autocomplete';
import { EditorState } from '@codemirror/state';
import { describe, expect, it } from 'vitest';

import { completeName, type ScriptNames } from './script-names';

const names: ScriptNames = {
  requests: [
    { path: 'Auth/Login', method: 'POST' },
    { path: "Bob's ${list}", method: 'GET' },
  ],
  variables: ['baseUrl', 'token'],
  xml: ['<Order id="7"><price>4.20</price></Order>'],
};

/** The suggestions with the cursor at `|`, and the text after choosing the first or `choice`. */
function at(text: string, choice = 0) {
  const pos = text.indexOf('|');
  const doc = text.slice(0, pos) + text.slice(pos + 1);
  const result = completeName(
    names,
    new CompletionContext(EditorState.create({ doc }), pos, false),
  );
  if (!result) return null;
  const chosen = result.options[choice]?.apply as string;
  return {
    labels: result.options.map((option) => option.label),
    text: doc.slice(0, result.from) + chosen + doc.slice(result.to ?? pos),
  };
}

describe('names in scripts', () => {
  it('suggests requests in send', () => {
    expect(at("await send('|')")).toEqual({
      labels: ['Auth/Login', "Bob's ${list}"],
      text: "await send('Auth/Login')",
    });
    expect(at('step("x", () => send("Auth/L|"))')?.text).toBe(
      'step("x", () => send("Auth/Login"))',
    );
    // Nothing typed yet: with quotes.
    expect(at('await send(|)')?.text).toBe("await send('Auth/Login')");
    expect(at('await send(|')?.text).toBe("await send('Auth/Login'");
  });

  it('suggests variables in env.get, env.has and env.set', () => {
    for (const method of ['get', 'has', 'set']) {
      expect(at(`env.${method}('t|')`, 1)).toEqual({
        labels: ['baseUrl', 'token'],
        text: `env.${method}('token')`,
      });
    }
  });

  it('suggests what the last XML response has', () => {
    expect(at("res.xml().find('|')", 1)).toEqual({
      labels: ['/Order', '/Order/price'],
      text: "res.xml().find('/Order/price')",
    });
    expect(at("order?.findAll('pr|')", 1)?.text).toBe("order?.findAll('/Order/price')");
    expect(at("order.attribute('|')")?.text).toBe("order.attribute('id')");
    expect(at('res.xml().find(|)')?.text).toBe("res.xml().find('/Order')");
    expect(at('order.attribute(|)')?.text).toBe("order.attribute('id')");
    // Lists have a method of this name, too.
    expect(at('items.find(|)')).toBeNull();
  });

  it('replaces the whole name, but nothing behind an open string', () => {
    expect(at("send('Au|th/Old', { body: 'x' })")?.text).toBe("send('Auth/Login', { body: 'x' })");
    expect(at("send('|); log('x')")?.text).toBe("send('Auth/Login); log('x')");
    expect(at("send('|")?.text).toBe("send('Auth/Login");
  });

  it('escapes what the quotes need', () => {
    expect(at("send('|')", 1)?.text).toBe("send('Bob\\'s ${list}')");
    expect(at('send("|")', 1)?.text).toBe('send("Bob\'s ${list}")');
    expect(at('send(`|`)', 1)?.text).toBe("send(`Bob's \\${list}`)");
  });

  it('goes on filtering only inside the same string', () => {
    const state = (doc: string) => EditorState.create({ doc });
    const doc = "send('A";
    const result = completeName(names, new CompletionContext(state(doc), doc.length, false));
    const valid = result?.validFor;
    if (typeof valid !== 'function') throw new Error('expected a function');
    expect(valid('Auth', 6, 10, state("send('Auth"))).toBe(true);
    expect(valid("Auth'", 6, 11, state("send('Auth'"))).toBe(false);
    expect(valid('expect', 0, 6, state('expect'))).toBe(false);
  });

  it('stays out of everything else', () => {
    for (const text of [
      "log('|')",
      "resend('|')",
      "mail.send('|')",
      "send('Auth/Login'|)",
      "send('Auth/Login', '|')",
      'send(|path)',
      '|',
    ]) {
      expect(at(text), text).toBeNull();
    }
  });
});
