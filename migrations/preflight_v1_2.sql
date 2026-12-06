-- Run this read-only report against a backed-up V1.1.0 DB before applying 0002.
-- Any returned row requires operator review; do not auto-delete or auto-merge data.
SELECT 'cross_work_item_iteration_dependency' AS issue, d.iteration_id AS entity_id, d.depends_on_iteration_id AS related_id
FROM development_iteration_dependencies d
JOIN development_iterations a ON a.iteration_id=d.iteration_id
JOIN development_iterations b ON b.iteration_id=d.depends_on_iteration_id
WHERE a.work_item_revision_id <> b.work_item_revision_id;
SELECT 'cross_work_item_task_dependency' AS issue, d.development_task_id AS entity_id, d.depends_on_task_id AS related_id
FROM development_task_dependencies d
JOIN development_tasks a ON a.development_task_id=d.development_task_id
JOIN development_tasks b ON b.development_task_id=d.depends_on_task_id
WHERE a.work_item_revision_id <> b.work_item_revision_id;
SELECT 'multiple_live_assignments' AS issue, node_task_id AS entity_id, CAST(COUNT(*) AS TEXT) AS related_id
FROM task_assignments WHERE state IN ('prepared','preflight_passed','locked','dispatched','dispatch_unknown','interrupted')
GROUP BY node_task_id HAVING COUNT(*) > 1;
SELECT 'multiple_active_host_bindings' AS issue, employee_session_id AS entity_id, cli_fingerprint || ':' || adapter_id AS related_id
FROM host_session_bindings WHERE state='active' GROUP BY employee_session_id,cli_fingerprint,adapter_id HAVING COUNT(*) > 1;
SELECT 'multiple_active_rework_cycles' AS issue, defect_id AS entity_id, CAST(COUNT(*) AS TEXT) AS related_id
FROM rework_cycles WHERE state IN ('opened','assigned','fixing','fix_review','qa_pending','retesting','reopened','escalated')
GROUP BY defect_id HAVING COUNT(*) > 1;
SELECT 'invalid_workflow_edge_endpoint' AS issue, edge_id AS entity_id, from_node_key || '->' || to_node_key AS related_id
FROM workflow_edges e WHERE NOT EXISTS (SELECT 1 FROM workflow_nodes n WHERE n.workflow_version_id=e.workflow_version_id AND n.node_key=e.from_node_key)
 OR NOT EXISTS (SELECT 1 FROM workflow_nodes n WHERE n.workflow_version_id=e.workflow_version_id AND n.node_key=e.to_node_key);

SELECT 'iteration_work_item_revision_mismatch' AS issue, i.iteration_id AS entity_id, i.work_item_revision_id AS related_id
FROM development_iterations i LEFT JOIN work_item_revisions r ON r.work_item_revision_id=i.work_item_revision_id AND r.work_item_id=i.work_item_id
WHERE r.work_item_revision_id IS NULL;
SELECT 'development_task_plan_scope_mismatch' AS issue, d.development_task_id AS entity_id, d.iteration_id AS related_id
FROM development_tasks d LEFT JOIN development_iterations i ON i.iteration_id=d.iteration_id AND i.work_item_id=d.work_item_id AND i.work_item_revision_id=d.work_item_revision_id
WHERE i.iteration_id IS NULL;

SELECT 'employee_concurrency_not_one' AS issue, employee_id AS entity_id, CAST(concurrency_limit AS TEXT) AS related_id
FROM employee_profiles WHERE concurrency_limit <> 1;
SELECT 'multiple_active_task_claims' AS issue, development_task_id AS entity_id, CAST(COUNT(*) AS TEXT) AS related_id
FROM development_task_claims WHERE claim_state='active'
GROUP BY development_task_id HAVING COUNT(*) > 1;
SELECT 'work_item_revision_repository_mismatch' AS issue, r.work_item_revision_id AS entity_id, r.repository_id AS related_id
FROM work_item_revisions r JOIN work_items w ON w.work_item_id=r.work_item_id
JOIN project_repositories p ON p.repository_id=r.repository_id WHERE p.project_id <> w.project_id;
SELECT 'workflow_run_snapshot_mismatch' AS issue, r.workflow_run_id AS entity_id, r.work_item_revision_id AS related_id
FROM workflow_runs r LEFT JOIN work_item_revisions w ON w.work_item_revision_id=r.work_item_revision_id
WHERE w.work_item_id IS NULL OR w.work_item_id <> r.work_item_id OR w.workflow_version_id <> r.workflow_version_id OR w.team_version_id <> r.team_version_id;
SELECT 'executor_mapping_snapshot_or_role_mismatch' AS issue, m.mapping_id AS entity_id, m.node_definition_id AS related_id
FROM node_executor_mappings m JOIN work_item_revisions r ON r.work_item_revision_id=m.work_item_revision_id
LEFT JOIN workflow_nodes n ON n.node_definition_id=m.node_definition_id AND n.workflow_version_id=r.workflow_version_id
LEFT JOIN team_version_members tm ON tm.team_member_id=m.team_member_id AND tm.team_version_id=r.team_version_id AND tm.employee_id=m.employee_id AND tm.enabled=1
WHERE n.node_definition_id IS NULL OR tm.team_member_id IS NULL OR
 (n.required_role_version_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=tm.team_member_id AND q.role_version_id=n.required_role_version_id));
SELECT 'workflow_node_task_snapshot_mismatch' AS issue, n.node_task_id AS entity_id, n.node_key AS related_id
FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
LEFT JOIN workflow_nodes d ON d.node_definition_id=n.node_definition_id AND d.workflow_version_id=r.workflow_version_id AND d.node_key=n.node_key
WHERE n.task_kind='workflow_node' AND d.node_definition_id IS NULL;
SELECT 'development_node_task_snapshot_mismatch' AS issue, n.node_task_id AS entity_id, n.development_task_id AS related_id
FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
LEFT JOIN development_tasks d ON d.development_task_id=n.development_task_id AND d.work_item_id=r.work_item_id AND d.work_item_revision_id=r.work_item_revision_id
WHERE n.task_kind='development_task' AND d.development_task_id IS NULL;
SELECT 'employee_session_project_scope_mismatch' AS issue, s.employee_session_id AS entity_id, s.work_item_id AS related_id
FROM employee_sessions s LEFT JOIN work_items w ON w.work_item_id=s.work_item_id
WHERE (s.work_item_id IS NOT NULL AND (w.work_item_id IS NULL OR s.project_id <> w.project_id)) OR
 (s.scope_type='work_item' AND (s.logical_context_key <> 'work-item:' || s.work_item_id OR s.work_item_id IS NULL)) OR
 (s.scope_type='project_ops' AND (s.work_item_id IS NOT NULL OR s.logical_context_key <> 'project-ops:' || s.project_id)) OR
 (s.scope_type='controlled_shared' AND (s.work_item_id IS NOT NULL OR s.logical_context_key NOT LIKE 'shared:%'));
SELECT 'task_assignment_employee_team_or_role_mismatch' AS issue, a.assignment_id AS entity_id, a.employee_id AS related_id
FROM task_assignments a JOIN node_tasks n ON n.node_task_id=a.node_task_id
JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
LEFT JOIN team_version_members m ON m.team_version_id=wr.team_version_id AND m.employee_id=a.employee_id AND m.enabled=1
LEFT JOIN workflow_nodes wn ON n.task_kind='workflow_node' AND wn.node_definition_id=n.node_definition_id
LEFT JOIN development_task_revisions dtr ON n.task_kind='development_task' AND dtr.development_task_id=n.development_task_id AND dtr.revision_no=(SELECT MAX(x.revision_no) FROM development_task_revisions x WHERE x.development_task_id=n.development_task_id)
WHERE m.team_member_id IS NULL OR
 (COALESCE(wn.required_role_version_id,dtr.required_role_version_id) IS NOT NULL AND NOT EXISTS
  (SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=m.team_member_id AND q.role_version_id=COALESCE(wn.required_role_version_id,dtr.required_role_version_id)));
SELECT 'task_workspace_repository_mismatch' AS issue, tw.workspace_id AS entity_id, tw.repository_id AS related_id
FROM task_workspaces tw JOIN node_tasks n ON n.node_task_id=tw.node_task_id
JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
WHERE wr.repository_id IS NULL OR wr.repository_id <> tw.repository_id;
SELECT 'attempt_employee_session_context_mismatch' AS issue, a.attempt_id AS entity_id, a.employee_session_id AS related_id
FROM attempts a JOIN task_assignments x ON x.assignment_id=a.assignment_id
JOIN node_tasks n ON n.node_task_id=a.node_task_id JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
JOIN work_items w ON w.work_item_id=r.work_item_id JOIN employee_sessions s ON s.employee_session_id=a.employee_session_id
WHERE a.employee_session_id IS NOT NULL AND
 (x.employee_id <> s.employee_id OR s.project_id <> w.project_id OR s.scope_type <> 'work_item' OR s.work_item_id <> w.work_item_id);
SELECT 'attempt_host_binding_assignment_mismatch' AS issue, a.attempt_id AS entity_id, a.binding_id AS related_id
FROM attempts a JOIN task_assignments x ON x.assignment_id=a.assignment_id
JOIN host_session_bindings b ON b.binding_id=a.binding_id
WHERE a.binding_id IS NOT NULL AND
 (b.employee_session_id <> a.employee_session_id OR b.cli_installation_id <> x.cli_installation_id OR
  b.cli_fingerprint <> x.cli_fingerprint OR b.adapter_id <> x.adapter_id OR b.working_directory <> x.working_directory);
SELECT 'defect_scope_mismatch' AS issue, d.defect_id AS entity_id, d.qa_node_task_id AS related_id
FROM defects d LEFT JOIN node_tasks q ON q.node_task_id=d.qa_node_task_id
LEFT JOIN workflow_runs r ON r.workflow_run_id=q.workflow_run_id
LEFT JOIN development_tasks t ON t.development_task_id=d.target_development_task_id
LEFT JOIN attempts a ON a.attempt_id=d.qa_attempt_id
WHERE q.node_task_id IS NULL OR q.task_kind <> 'workflow_node' OR r.work_item_id <> d.work_item_id OR
 (d.qa_attempt_id IS NOT NULL AND (a.attempt_id IS NULL OR a.node_task_id <> d.qa_node_task_id)) OR
 (d.target_development_task_id IS NOT NULL AND (t.development_task_id IS NULL OR t.work_item_id <> d.work_item_id));
SELECT 'rework_attempt_node_mismatch' AS issue, c.rework_cycle_id AS entity_id, c.fix_attempt_id || ':' || c.qa_retest_attempt_id AS related_id
FROM rework_cycles c
LEFT JOIN attempts fa ON fa.attempt_id=c.fix_attempt_id
LEFT JOIN attempts qa ON qa.attempt_id=c.qa_retest_attempt_id
WHERE (c.fix_attempt_id IS NOT NULL AND (fa.attempt_id IS NULL OR fa.node_task_id <> c.execution_node_task_id)) OR
 (c.qa_retest_attempt_id IS NOT NULL AND (qa.attempt_id IS NULL OR qa.node_task_id <> c.qa_retest_node_task_id)) OR
 (c.state='closed' AND (c.fix_attempt_id IS NULL OR c.qa_retest_attempt_id IS NULL OR c.fix_commit_hash IS NULL OR c.qa_retest_commit_hash <> c.fix_commit_hash));
SELECT 'handoff_cross_run' AS issue, h.handoff_id AS entity_id, h.target_node_task_id AS related_id
FROM handoffs h JOIN node_tasks s ON s.node_task_id=h.source_node_task_id
JOIN node_tasks t ON t.node_task_id=h.target_node_task_id
WHERE s.workflow_run_id <> t.workflow_run_id OR s.node_task_id=t.node_task_id;
SELECT 'task_artifact_project_mismatch' AS issue, ta.node_task_id || ':' || COALESCE(ta.attempt_id,'') AS entity_id, ta.artifact_id AS related_id
FROM task_artifacts ta JOIN node_tasks n ON n.node_task_id=ta.node_task_id
JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id JOIN work_items w ON w.work_item_id=r.work_item_id
JOIN artifacts a ON a.artifact_id=ta.artifact_id WHERE a.project_id <> w.project_id;

SELECT 'team_member_role_not_global_qualification' AS issue, q.team_member_id AS entity_id, q.role_version_id AS related_id
FROM team_member_role_qualifications q JOIN team_version_members tm ON tm.team_member_id=q.team_member_id
JOIN role_versions rv ON rv.role_version_id=q.role_version_id
WHERE NOT EXISTS (SELECT 1 FROM employee_role_qualifications eq WHERE eq.employee_id=tm.employee_id AND eq.role_id=rv.role_id);
SELECT 'development_task_claim_scope_mismatch' AS issue, c.claim_id AS entity_id, c.development_task_id AS related_id
FROM development_task_claims c JOIN development_tasks d ON d.development_task_id=c.development_task_id
JOIN work_item_revisions wr ON wr.work_item_revision_id=d.work_item_revision_id
LEFT JOIN team_version_members tm ON tm.team_member_id=c.team_member_id AND tm.team_version_id=wr.team_version_id AND tm.employee_id=c.employee_id AND tm.enabled=1
WHERE c.team_member_id IS NULL OR tm.team_member_id IS NULL OR
 (d.required_role_version_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=tm.team_member_id AND q.role_version_id=d.required_role_version_id));
SELECT 'node_task_current_reference_mismatch' AS issue, n.node_task_id AS entity_id, COALESCE(n.current_assignment_id,n.current_attempt_id) AS related_id
FROM node_tasks n
WHERE (n.current_assignment_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task_assignments a WHERE a.assignment_id=n.current_assignment_id AND a.node_task_id=n.node_task_id)) OR
 (n.current_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=n.current_attempt_id AND a.node_task_id=n.node_task_id));
