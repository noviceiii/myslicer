export interface History<T> {
  past: T[];
  present: T;
  future: T[];
  limit: number;
}

export function historyOf<T>(present: T, limit = 50): History<T> {
  return { past: [], present, future: [], limit };
}

export function commit<T>(history: History<T>, next: T): History<T> {
  const past = [...history.past, history.present];
  const trimmed =
    past.length > history.limit
      ? past.slice(past.length - history.limit)
      : past;
  return { ...history, past: trimmed, present: next, future: [] };
}

export function undo<T>(history: History<T>): History<T> {
  const previous = history.past.at(-1);
  if (previous === undefined) {
    return history;
  }
  return {
    ...history,
    past: history.past.slice(0, -1),
    present: previous,
    future: [history.present, ...history.future],
  };
}

export function redo<T>(history: History<T>): History<T> {
  const next = history.future[0];
  if (next === undefined) {
    return history;
  }
  return {
    ...history,
    past: [...history.past, history.present],
    present: next,
    future: history.future.slice(1),
  };
}
