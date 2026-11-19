# metamorphic gives a cut-off original's rewrites five times its limit

`honki/tools/metamorphic.py` records an original cut off at 600 s as taking
600 s, so its rewrites get 3000 s. A rewrite that finishes in that time is
reported as a difference (`orig: rc=timeout`, rewrite `rc=0`) though no
verdict was shown to differ; with a 120 s limit for both, neither would have
been reported. A case honki hangs on costs 600 + 3000 + 600 + 3000 = 7200 s,
equal to the run's own `timeout 7200`, so the gate is killed with no report.
Seen with a fake checker and the limits scaled to 10/3 s: a false difference,
and 121 s wall for a full hang (12 x the base limit).

Candidate fixes: treat a cut-off original as having no verdict and report its
rewrites as such, or cap a rewrite's limit at the base limit.
