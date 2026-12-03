/**
 * Notification channel selection.
 *
 * Windows desktop does not gate notifications behind a runtime permission prompt, but the product
 * must still degrade safely on hosts/configurations where notifications are unavailable or blocked
 * by the OS. The shell therefore always keeps a tray fallback.
 */
export type NotificationPermission = "granted" | "denied" | "unsupported";
export type NotificationChannel = "os" | "tray";

export interface NotificationPlan {
  channel: NotificationChannel;
  /** Whether the shell may rely on the OS notification for this message. */
  osNotification: boolean;
  reason: string;
}

export function selectChannel(permission: NotificationPermission, osNotificationSendable: boolean): NotificationPlan {
  if (permission === "unsupported") {
    return { channel: "tray", osNotification: false, reason: "宿主不支持通知 API" };
  }
  if (permission === "denied") {
    return { channel: "tray", osNotification: false, reason: "通知权限被拒绝，降级为托盘提示" };
  }
  if (!osNotificationSendable) {
    return { channel: "tray", osNotification: false, reason: "通知发送失败，降级为托盘提示" };
  }
  return { channel: "os", osNotification: true, reason: "通知通道可用" };
}

/** A blocked close must always produce at least one visible channel. */
export function guardNoticeChannels(plan: NotificationPlan): NotificationChannel[] {
  return plan.channel === "os" ? ["os", "tray"] : ["tray"];
}
