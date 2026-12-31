/** Date and time in a time zone, as shown on a wall clock (`utc`: its fields read as UTC). */
interface Wall {
  utc: number;
  zone: string | undefined;
}

const PATTERNS: Record<string, string> = {
  $now: 'yyyy-MM-ddTHH:mm:ss',
  $today: 'yyyy-MM-dd',
  $isoTimestamp: 'yyyy-MM-ddTHH:mm:ss.SSSZ',
};
const ISO_PATTERN = 'yyyy-MM-ddTHH:mm:ssXXX';
const UNIT_MS: Record<string, number> = { s: 1000, m: 60_000, h: 3_600_000 };
const DAY_MS = 86_400_000;

/** `at` (milliseconds since 1970) on the wall clock of `zone`; throws for an unknown zone. */
function wallOf(at: number, zone: string | undefined): Wall {
  const parts = new Intl.DateTimeFormat('en-US', {
    timeZone: zone,
    calendar: 'iso8601',
    numberingSystem: 'latn',
    hourCycle: 'h23',
    year: 'numeric',
    month: 'numeric',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    second: 'numeric',
  }).formatToParts(at);
  const part = (type: string) => Number(parts.find((entry) => entry.type === type)?.value);
  const millis = ((at % 1000) + 1000) % 1000;
  const utc = Date.UTC(
    part('year'),
    part('month') - 1,
    part('day'),
    part('hour'),
    part('minute'),
    part('second'),
    millis,
  );
  return { utc, zone };
}

/** The moment a wall clock shows this; a time skipped in spring moves on, a doubled one is the first. */
function momentOf({ utc, zone }: Wall): number {
  const offsetAt = (at: number) => wallOf(at, zone).utc - at;
  const before = offsetAt(utc - DAY_MS);
  const after = offsetAt(utc + DAY_MS);
  const early = utc - before;
  return before === after || offsetAt(early) === before || offsetAt(utc - after) !== after
    ? early
    : utc - after;
}

/** `at` moved by a shift like `+2h` in `zone`: days and longer keep the time of day. */
function shifted(at: number, zone: string | undefined, count: number, unit: string): number {
  if (unit in UNIT_MS) return at + count * UNIT_MS[unit]!;
  const { utc } = wallOf(at, zone);
  if (unit === 'd' || unit === 'w') {
    return momentOf({ utc: utc + count * (unit === 'w' ? 7 : 1) * DAY_MS, zone });
  }
  const date = new Date(utc);
  const day = date.getUTCDate();
  date.setUTCDate(1);
  date.setUTCMonth(date.getUTCMonth() + count * (unit === 'y' ? 12 : 1));
  // The 31st of a shorter month is its last day.
  const last = new Date(Date.UTC(date.getUTCFullYear(), date.getUTCMonth() + 1, 0)).getUTCDate();
  date.setUTCDate(Math.min(day, last));
  return momentOf({ utc: date.getTime(), zone });
}

function written(at: number, zone: string | undefined, pattern: string): string {
  const { utc } = wallOf(at, zone);
  const date = new Date(utc);
  const two = (value: number) => String(value).padStart(2, '0');
  const minutes = Math.trunc((utc - at) / 60_000);
  const distance = `${minutes < 0 ? '-' : '+'}${two(Math.trunc(Math.abs(minutes) / 60))}:${two(Math.abs(minutes) % 60)}`;
  const fields: Record<string, string> = {
    yyyy: String(date.getUTCFullYear()).padStart(4, '0'),
    yy: two(date.getUTCFullYear() % 100),
    MM: two(date.getUTCMonth() + 1),
    dd: two(date.getUTCDate()),
    HH: two(date.getUTCHours()),
    mm: two(date.getUTCMinutes()),
    ss: two(date.getUTCSeconds()),
    SSS: String(date.getUTCMilliseconds()).padStart(3, '0'),
    XXX: minutes === 0 ? 'Z' : distance,
  };
  return pattern.replace(/yyyy|yy|MM|dd|HH|mm|ss|SSS|XXX/g, (name) => fields[name]!);
}

/** A moment relative to `now`: shifts, a time zone and a format in any order after the name. */
function momentValue(name: string, how: string, now: number, local?: string): string | undefined {
  const isFree = name === '$now' || name === '$today';
  if (!isFree && !['$timestamp', '$timestampMs', '$isoTimestamp'].includes(name)) return undefined;
  const words = how.match(/'[^']*'|[^\s']\S*/g) ?? [];
  // Something was no word: a quote that is not closed.
  if (words.join('').replace(/\s/g, '') !== how.replace(/\s/g, '')) return undefined;
  const shifts: [number, string][] = [];
  let zone: string | undefined;
  let pattern: string | undefined;
  for (const word of words) {
    const shift = /^([+-]\d{1,9})(s|m|h|d|w|mo|y)$/.exec(word);
    if (shift) {
      shifts.push([Number(shift[1]), shift[2]!]);
    } else if (!isFree) {
      return undefined;
    } else if (word === 'iso' || word.startsWith("'")) {
      if (pattern !== undefined) return undefined;
      pattern = word === 'iso' ? ISO_PATTERN : word.slice(1, -1);
    } else {
      // Numbers like +02:00 are zones for JavaScript only.
      if (zone !== undefined || /^[+-]/.test(word)) return undefined;
      zone = word;
    }
  }
  const at = isFree ? (zone ?? local) : 'UTC';
  try {
    let moment = now;
    if (name === '$today') {
      const { utc } = wallOf(now, at);
      moment = momentOf({ utc: Math.floor(utc / DAY_MS) * DAY_MS, zone: at });
    }
    for (const [count, unit] of shifts) moment = shifted(moment, at, count, unit);
    const { utc } = wallOf(moment, at);
    const year = new Date(utc).getUTCFullYear();
    if (!(year >= 0 && year <= 9999)) return undefined;
    if (name === '$timestamp') return String(Math.floor(moment / 1000));
    if (name === '$timestampMs') return String(moment);
    return written(moment, at, pattern ?? PATTERNS[name]!);
  } catch {
    // An unknown time zone, or a time JavaScript has no date for.
    return undefined;
  }
}

function randomLetters(length: number): string {
  const letters = 'abcdefghijklmnopqrstuvwxyz0123456789';
  return Array.from({ length }, () => letters[Math.floor(Math.random() * letters.length)]).join('');
}

/**
 * What `{{$uuid}}`, `{{$now +2h}}` and the like stand for, made anew every time; `undefined` if
 * `text` is none. `local` is the time zone where none is named, else the computer's.
 */
export function dynamicValue(text: string, now = Date.now(), local?: string): string | undefined {
  const [name = '', ...rest] = text.split(/\s+/);
  const numbers = rest.filter((word) => word !== '');
  switch (name) {
    case '$uuid':
    case '$guid':
    case '$randomUUID':
      return numbers.length === 0 ? crypto.randomUUID() : undefined;
    case '$randomInt': {
      const [min = 0, max = 1000] = numbers.map(Number);
      const isRange = numbers.length === 0 || numbers.length === 2;
      if (!isRange || !numbers.every((word) => /^[+-]?\d+$/.test(word))) return undefined;
      if (!Number.isSafeInteger(min) || !Number.isSafeInteger(max) || min > max) return undefined;
      return String(Math.min(max, min + Math.floor(Math.random() * (max - min + 1))));
    }
    case '$randomString': {
      const length = Number(numbers[0] ?? 16);
      if (numbers.length > 1 || !/^\+?\d+$/.test(numbers[0] ?? '16')) return undefined;
      return length >= 1 && length <= 10_000 ? randomLetters(length) : undefined;
    }
    case '$randomEmail':
      return numbers.length === 0 ? `user-${randomLetters(10)}@example.com` : undefined;
    default:
      return momentValue(name, text.slice(name.length), now, local);
  }
}
