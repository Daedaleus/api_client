import { describe, expect, it } from 'vitest';

import { xmlValueAt } from './xml-value';

const TEXT = `<?xml version="1.0"?>
<s:Envelope xmlns:s="urn:s">
  <!-- <price>no</price> -->
  <s:Body>
    <item id="1 > 0" s:kind='a&amp;b'>green</item>
    <item/>
    <item>it's &lt;black&gt;</item>
    <raw><![CDATA[<x>]]></raw>
  </s:Body>
</s:Envelope>`;

const at = (part: string) => xmlValueAt(TEXT, TEXT.indexOf(part));

describe('xmlValueAt', () => {
  it('finds elements by their text', () => {
    expect(at('green')).toEqual({
      path: '/Envelope/Body/item',
      source: 'green',
      test: "test('/Envelope/Body/item', () => {\n  expect(res.xml().find('/Envelope/Body/item')?.text).toBe('green');\n});",
      variable: "env.set('item', res.xml().find('/Envelope/Body/item')?.text ?? '');",
    });
    expect(at('item/>')).toMatchObject({ path: '/Envelope/Body/item[2]', source: '' });
    const last = at('black');
    expect(last?.path).toBe('/Envelope/Body/item[3]');
    expect(last?.test).toContain(".toBe('it\\'s <black>');");
    expect(at('x>]]>')?.test).toContain(".toBe('<x>');");
  });

  it('finds attributes', () => {
    expect(at('> 0"')).toEqual({
      path: '/Envelope/Body/item/@id',
      source: '1 > 0',
      test: "test('/Envelope/Body/item/@id', () => {\n  expect(res.xml().find('/Envelope/Body/item')?.attribute('id')).toBe('1 > 0');\n});",
      variable: "env.set('id', res.xml().find('/Envelope/Body/item')?.attribute('id') ?? '');",
    });
    expect(at('kind')?.test).toContain(".attribute('kind')).toBe('a&b');");
  });

  it('only checks that an element with others in it exists', () => {
    const body = at('s:Body');
    expect(body).toMatchObject({ path: '/Envelope/Body', source: '<Body>' });
    expect(body?.test).toContain("expect(res.xml().find('/Envelope/Body')).toBeDefined();");
    expect(at('/s:Body')?.path).toBe('/Envelope/Body');
    expect(at('urn:s')?.path).toBe('/Envelope');
    expect(at('no<')?.path).toBe('/Envelope');
  });

  it('finds nothing outside the root element', () => {
    expect(at('version')).toBeNull();
    expect(xmlValueAt('', 0)).toBeNull();
  });
});
