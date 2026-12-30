// Comparing two texts line by line (Myers' algorithm: the fewest changes).

export interface DiffLine {
  kind: 'same' | 'removed' | 'added';
  text: string;
}

/** Unchanged lines left out between changes. */
export interface DiffGap {
  kind: 'gap';
  count: number;
}

/**
 * With more changes than this the middle counts as replaced: finding the
 * fewest changes in very different texts takes long and helps nobody.
 */
const MAX_CHANGES = 1_000;

/** The lines of both texts: removed ones are only in `before`, added ones only in `after`. */
export function diffLines(before: string, after: string): DiffLine[] {
  const old = before === '' ? [] : before.split('\n');
  const now = after === '' ? [] : after.split('\n');
  let start = 0;
  while (start < old.length && start < now.length && old[start] === now[start]) start++;
  let end = 0;
  while (
    end < old.length - start &&
    end < now.length - start &&
    old[old.length - 1 - end] === now[now.length - 1 - end]
  ) {
    end++;
  }
  const middle = changes(old.slice(start, old.length - end), now.slice(start, now.length - end));
  return [...old.slice(0, start).map(same), ...middle, ...old.slice(old.length - end).map(same)];
}

/** `lines` with long unchanged parts left out, except `context` lines around changes. */
export function folded(lines: DiffLine[], context = 3): (DiffLine | DiffGap)[] {
  const near = lines.map(() => false);
  lines.forEach((line, index) => {
    if (line.kind === 'same') return;
    const last = Math.min(lines.length - 1, index + context);
    for (let i = Math.max(0, index - context); i <= last; i++) near[i] = true;
  });
  const shown: (DiffLine | DiffGap)[] = [];
  lines.forEach((line, index) => {
    const before = shown.at(-1);
    if (near[index]) shown.push(line);
    else if (before?.kind === 'gap') before.count++;
    else shown.push({ kind: 'gap', count: 1 });
  });
  return shown;
}

const same = (text: string): DiffLine => ({ kind: 'same', text });
const removed = (text: string): DiffLine => ({ kind: 'removed', text });
const added = (text: string): DiffLine => ({ kind: 'added', text });

function changes(old: string[], now: string[]): DiffLine[] {
  // reach[k]: how far into `old` one gets on diagonal k (old - now) with the
  // changes so far; the steps are kept to walk back.
  let reach = new Map<number, number>([[1, 0]]);
  const steps: Map<number, number>[] = [];
  const limit = Math.min(old.length + now.length, MAX_CHANGES);
  for (let count = 0; count <= limit; count++) {
    steps.push(reach);
    const next = new Map(reach);
    for (let k = -count; k <= count; k += 2) {
      let x = goesDown(reach, k, count) ? at(reach, k + 1) : at(reach, k - 1) + 1;
      while (x < old.length && x - k < now.length && old[x] === now[x - k]) x++;
      next.set(k, x);
      if (x >= old.length && x - k >= now.length) return walkBack(old, now, steps);
    }
    reach = next;
  }
  return [...old.map(removed), ...now.map(added)];
}

const at = (reach: Map<number, number>, k: number) => reach.get(k) ?? -1;

/** Whether diagonal `k` is reached by adding a line (else by removing one). */
function goesDown(reach: Map<number, number>, k: number, count: number): boolean {
  return k === -count || (k !== count && at(reach, k - 1) < at(reach, k + 1));
}

function walkBack(old: string[], now: string[], steps: Map<number, number>[]): DiffLine[] {
  const lines: DiffLine[] = [];
  let x = old.length;
  let y = now.length;
  for (let count = steps.length - 1; count >= 0; count--) {
    const reach = steps[count]!;
    const k = x - y;
    const from = goesDown(reach, k, count) ? k + 1 : k - 1;
    const fromX = at(reach, from);
    const fromY = fromX - from;
    while (x > Math.max(fromX, 0) && y > Math.max(fromY, 0) && old[x - 1] === now[y - 1]) {
      // The equal lines after the change.
      if (x === fromX || y === fromY) break;
      lines.push(same(old[x - 1]!));
      x--;
      y--;
    }
    if (count === 0) break;
    lines.push(from === k + 1 ? added(now[y - 1]!) : removed(old[x - 1]!));
    x = fromX;
    y = fromY;
  }
  return lines.reverse();
}
