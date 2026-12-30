// The timeline of a flow's test as a line of stations: each step or request
// is a station, and what happened in it (or after it) hangs below.

import type { FlowTimelineEntry } from './types';

export interface Station {
  /** The step or request; `null` for what came before the first one. */
  entry: FlowTimelineEntry | null;
  details: FlowTimelineEntry[];
  passed: boolean;
}

/** Whether an event went wrong; `null` where that makes no sense. */
export function succeeded({ event }: FlowTimelineEntry): boolean | null {
  if (event.kind === 'step') return event.failure === null;
  if (event.kind === 'check') return event.passed;
  if (event.kind === 'request') return event.request.outcome.kind === 'response';
  return null;
}

export function stations(timeline: FlowTimelineEntry[]): Station[] {
  const found: Station[] = [];
  for (const entry of timeline) {
    const { kind } = entry.event;
    const passed = succeeded(entry) !== false;
    const last = found.at(-1);
    if (entry.depth === 0 && (kind === 'step' || kind === 'request')) {
      found.push({ entry, details: [], passed });
    } else if (last && kind !== 'retry') {
      last.details.push(entry);
      last.passed &&= passed;
    } else {
      // Also a new attempt: it starts over.
      found.push({ entry: null, details: [entry], passed });
    }
  }
  return found;
}

/** The line a failure names (`… (line 4)`), or `null`. */
export function failedLine(failure: string): number | null {
  const line = /\(line (\d+)\)\s*$/.exec(failure)?.[1];
  return line === undefined ? null : Number(line);
}
