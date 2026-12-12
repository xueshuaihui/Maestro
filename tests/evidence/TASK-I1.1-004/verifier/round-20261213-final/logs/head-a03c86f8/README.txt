Build logs from the first half of this session, when the worktree HEAD was
a03c86f853950fbeb568126aac1f3eb81f950bee. While the session was running, the
fix implementer committed 59900d99b3ea833df346cea356409d006e751aee
(fix(i1.1-004): cap JSON recursion depth to 128 before authentication) on top
of a03c86f8 and rebuilt the release binary. Per the fix-closure rule the
a03c86f8 evidence was invalidated; the final round re-ran the full matrix on
59900d99. The S01 step recordings of the a03c86f8 run are kept under
logs/attempt2/scenario-steps-s02-attempt1.ndjson (mixed with the first S02
attempt) and logs/attempt1/, attempt3/.
