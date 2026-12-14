import { describe, expect, it } from "vitest";
import { commit, historyOf, redo, undo } from "./history";

describe("history", () => {
  it("undoes and redoes a project edit", () => {
    let history = historyOf({ name: "A" });
    history = commit(history, { name: "B" });
    history = commit(history, { name: "C" });
    history = undo(history);
    expect(history.present.name).toBe("B");
    history = redo(history);
    expect(history.present.name).toBe("C");
    history = undo(history);
    history = commit(history, { name: "D" });
    expect(history.future).toEqual([]);
    expect(history.present.name).toBe("D");
  });

  it("keeps at most the configured number of steps", () => {
    let history = historyOf(0, 2);
    history = commit(history, 1);
    history = commit(history, 2);
    history = commit(history, 3);
    expect(history.past).toEqual([1, 2]);
  });
});
