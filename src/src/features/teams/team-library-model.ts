/**
 * S4-I team library pure helpers.
 *
 * Kept free of React and IPC so both the page and the component tests can use
 * the exact same selection / duplicate rules without a DOM.
 */
import type {
  AssetView,
  BuiltinJobView,
  TeamMemberView,
} from "../../shared/api/ipc.js";

/** Only draft team versions can receive built-in jobs or lose members. */
export function draftTeams(teams: readonly AssetView[]): readonly AssetView[] {
  return teams.filter((team) => team.status === "draft");
}

/**
 * Resolve which team the members panel should show: keep the explicit
 * selection while it still exists, otherwise prefer the first draft team and
 * fall back to the first team (a published team is still viewable).
 */
export function pickSelectedTeam(
  teams: readonly AssetView[],
  selectedVersionId: string | null,
): AssetView | null {
  if (selectedVersionId !== null) {
    const current = teams.find((team) => team.version_id === selectedVersionId);
    if (current !== undefined) return current;
  }
  const drafts = draftTeams(teams);
  const firstDraft = drafts[0];
  if (firstDraft !== undefined) return firstDraft;
  return teams[0] ?? null;
}

/**
 * A built-in job is already adopted when any member of the team carries the
 * same `job_key`, or is qualified with the same built-in `role_version_id`
 * (a member row without a `job_key` can still carry the role version).
 */
export function isJobAdopted(
  job: Pick<BuiltinJobView, "job_key" | "role_version_id">,
  members: readonly TeamMemberView[],
): boolean {
  return members.some(
    (member) =>
      (member.job_key !== null && member.job_key === job.job_key) ||
      (member.role_version_id !== null && member.role_version_id === job.role_version_id),
  );
}

export interface JobBadge {
  readonly label: string;
  readonly tone: "neutral" | "amber";
}

/**
 * Every built-in job is a read-only template. Non-published role/version
 * statuses surface an extra amber badge so an archived or retired template is
 * never mistaken for an adoptable one.
 */
export function jobBadges(
  job: Pick<BuiltinJobView, "role_status" | "version_status">,
): readonly JobBadge[] {
  const badges: JobBadge[] = [{ label: "只读", tone: "neutral" }];
  if (job.role_status !== "published") {
    badges.push({ label: `岗位状态：${job.role_status}`, tone: "amber" });
  }
  if (job.version_status !== "published") {
    badges.push({ label: `版本状态：${job.version_status}`, tone: "amber" });
  }
  return badges;
}
