import { describe, expect, it } from "vitest";

import { closeDecision, describeCloseOutcome, quitPlan } from "../harness/lifecycle.js";

describe("window close policy", () => {
  it("allows close when no task is active", () => {
    expect(closeDecision({ activeTasks: 0, forceQuit: false })).toBe("allow");
    expect(describeCloseOutcome({ activeTasks: 0, forceQuit: false })).toEqual({
      decision: "allow",
      notice: null,
    });
  });

  it("blocks close while tasks are active and explains why", () => {
    const outcome = describeCloseOutcome({ activeTasks: 2, forceQuit: false });
    expect(outcome.decision).toBe("block");
    expect(outcome.notice).toContain("2");
  });

  it("lets an explicit quit win over active tasks", () => {
    expect(closeDecision({ activeTasks: 5, forceQuit: true })).toBe("allow");
  });

  it("rejects negative task counts as an invalid state instead of silently allowing", () => {
    expect(() => closeDecision({ activeTasks: -1, forceQuit: false })).toThrow(RangeError);
    expect(() => closeDecision({ activeTasks: 1.5, forceQuit: true })).toThrow(RangeError);
  });
});

describe("quit plan ordering", () => {
  it("stops the daemon before exiting the app", () => {
    expect(quitPlan({ daemonRunning: true, activeTasks: 0, forceQuit: false })).toEqual([
      "stop-daemon",
      "exit-app",
    ]);
  });

  it("does not stop a daemon that is not running", () => {
    expect(quitPlan({ daemonRunning: false, activeTasks: 0, forceQuit: false })).toEqual(["exit-app"]);
  });

  it("refuses to quit with active tasks unless forced", () => {
    expect(quitPlan({ daemonRunning: true, activeTasks: 1, forceQuit: false })).toEqual([
      "block:active-tasks",
    ]);
    expect(quitPlan({ daemonRunning: true, activeTasks: 1, forceQuit: true })).toEqual([
      "stop-daemon",
      "exit-app",
    ]);
  });
});
