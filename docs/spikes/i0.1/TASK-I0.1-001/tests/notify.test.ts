import { describe, expect, it } from "vitest";

import { guardNoticeChannels, selectChannel } from "../harness/notify.js";

describe("notification channel selection", () => {
  it("uses the OS notification when the channel works", () => {
    expect(selectChannel("granted", true)).toEqual({
      channel: "os",
      osNotification: true,
      reason: "通知通道可用",
    });
  });

  it("falls back to the tray when permission is denied", () => {
    const plan = selectChannel("denied", true);
    expect(plan.channel).toBe("tray");
    expect(plan.osNotification).toBe(false);
    expect(plan.reason).toContain("降级");
  });

  it("falls back to the tray when sending fails even though permission is granted", () => {
    expect(selectChannel("granted", false).channel).toBe("tray");
  });

  it("treats an unsupported host as tray-only", () => {
    expect(selectChannel("unsupported", true).channel).toBe("tray");
  });

  it("always leaves at least one visible channel for a blocked close", () => {
    expect(guardNoticeChannels(selectChannel("granted", true))).toEqual(["os", "tray"]);
    expect(guardNoticeChannels(selectChannel("denied", true))).toEqual(["tray"]);
  });
});
