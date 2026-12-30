// The documentation is a website, too, in English and German. These tests
// find broken links, missing translations and text Jekyll would swallow.
import { describe, expect, it } from 'vitest';

const ROOT = '../../../../docs/';
const files = import.meta.glob<string>('../../../../docs/**/*.md', {
  query: '?raw',
  import: 'default',
  eager: true,
});
/** Text by path below `docs`. */
const pages = new Map(
  Object.entries(files).map(([path, text]) => [
    path.slice(ROOT.length),
    text.replaceAll('\r\n', '\n'),
  ]),
);
const GERMAN = 'de/';

function withoutCode(text: string): string {
  return text.replace(/^```[\s\S]*?^```/gm, '').replace(/`[^`]*`/g, '');
}

/** The ids GitHub gives the headings of a page. */
function anchors(text: string): Set<string> {
  const headings = text.replace(/^```[\s\S]*?^```/gm, '').matchAll(/^#+ (.+)$/gm);
  return new Set(
    [...headings].map(([, heading = '']) =>
      heading
        .toLowerCase()
        .replace(/[^\p{L}\p{N}\s_-]/gu, '')
        .replaceAll(' ', '-'),
    ),
  );
}

/** `link` as seen from `page`, as a path below `docs`. */
function resolve(page: string, link: string): string {
  const base = `https://docs/${page}`;
  // One `..` too many would silently stay at the root.
  const depth = page.split('/').length - 1;
  const ups = link.split('/').filter((part) => part === '..').length;
  return ups > depth ? `outside docs: ${link}` : decodeURI(new URL(link, base).pathname).slice(1);
}

describe('documentation', () => {
  it('has pages', () => {
    expect(pages.size).toBeGreaterThan(20);
  });

  it.each([...pages.keys()])('%s has only links that lead somewhere', (page) => {
    const text = pages.get(page) ?? '';
    const broken = [...withoutCode(text).matchAll(/\]\(([^)\s]+)\)/g)]
      .map(([, link = '']) => link)
      .filter((link) => !/^(https?|mailto):/.test(link))
      .filter((link) => {
        const [path = '', anchor] = link.split('#');
        const target = path === '' ? page : resolve(page, path);
        const targetText = pages.get(target);
        if (targetText === undefined) return true;
        return anchor !== undefined && !anchors(targetText).has(anchor);
      });
    expect(broken).toEqual([]);
  });

  it('has every page for users in both languages, linked to each other', () => {
    const english = [...pages.keys()].filter(
      (page) => page.startsWith('manual/') || ['index.md', 'cli.md', 'scripting.md'].includes(page),
    );
    const german = [...pages.keys()].filter((page) => page.startsWith(GERMAN));
    expect(german.map((page) => page.slice(GERMAN.length)).sort()).toEqual(english.sort());
    for (const page of english) {
      const up = '../'.repeat(page.split('/').length - 1);
      expect(pages.get(page), page).toContain(`\n[Deutsch](${up}de/${page})\n`);
      expect(pages.get(GERMAN + page), page).toContain(`\n[English](${up}../${page})\n`);
    }
  });

  it('keeps {{variables}} from being filled in by Jekyll', () => {
    for (const [page, text] of pages) {
      const outside = text.replace(/<!-- \{% raw %\} -->[\s\S]*<!-- \{% endraw %\} -->/, '');
      expect(outside, page).not.toMatch(/\{\{|\{%/);
    }
  });
});
