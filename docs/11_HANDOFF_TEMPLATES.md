# 11 — Agent handoff templates and traceability
These templates start blank, not proof of completed tasks. Use real observations. Add as separate files in actual Git repo.

## STATUS.md
```markdown
# Current status
Candidate commit/snapshot: NOT_CREATED
Current phase: P0
Last accepted phase: NONE
Runtime tested platforms: NONE
Implemented requirement IDs: NONE
Open blockers: upstream exact SHA/licences and native build environment unverified
Next action: repo audit + minimal native workspace
Known limitations: documentation only
```

## UPSTREAM_LOCK.json
```json
{"schema":1,"upstreams":[],"audit_status":"NOT_RUN"}
```
Each item when verified: name, repository, tag/ref, commit SHA, source paths, declared licence, licence evidence path, selected version, dependency graph path, redistribution decision, tests, risk, fallback, reviewer. Never populate hash with fake value. Record new decisions, licence changes and reason separately in DECISIONS.md.

## REQUIREMENTS_TRACE.csv
Columns: req_id, requirement, phase, implementing_paths, test_ids, status, evidence, blocker. Populate REQ-01 through REQ-16 from docs/01, EXT-01 through EXT-04 optional. Initial status PLANNED. T01-T20 coverage from docs/09, add test IDs as needed; every delivered feature links to actual implementing files and acceptance evidence.

## TEST_RESULTS.json
```json
{"schema":1,"candidate":null,"environment":null,"results":[],"summary":"NOT_RUN"}
```
Each result: test_id, req_ids, method, command or operator procedure, fixture_hash, expected, actual, status, timestamp, evidence_path, notes. Use explicit NOT_RUN/BLOCKED/INCONCLUSIVE and reason. Do not fill with imaginary outcomes.

## Local build failure packet
Candidate SHA / source ZIP hash; OS/CPU/RAM; rust/toolchain/OpenCV versions; exact commands; exit status; first relevant compiler error, affected path/line, minimal reproduction; fixture hash (no private photo by default); last successful test; expected behavior; log relative path. Request AI Studio fix and regression test. Do not send API keys, credentials, private paths beyond necessary, or private factory data.

## Independent QA report
Candidate SHA; reviewer role; clean checkout result; requirements tested; test command/evidence; failing requirement ID, severity, expected/actual, reproduction and safe correction; retest needed; final status for each platform and dialect. If reviewer was also developer mark not independent.

## Physical worksheet
Station ID, camera/lens/mode/actual resolution, board measured dimensions/marker positions, instrument resolution/uncertainty, capture position, piece ID, expected geometry truth source, independent check data, raw/fit/imported measurement, signed/absolute error, repeat ranges, feature presence, screenshot reference and result. Blank until measurements exist.

## Optitex worksheet
PDS build/version; dialect; file hash; import settings and working units; sample piece count and names; expected/actual width/height/curve perimeter; cut/sew, notch/drill/grain/internal/fold/dart expected vs actual; scale/orientation; duplicate or missing features; reexport hash if available; reviewer date; result. Do not mark pass if feature cannot be verified.

## RELEASE_GATE.md
- [ ] Exact candidate source revision and dependencies locked
- [ ] Upstream licences/notices and SBOM reviewed
- [ ] Core features and negative regressions passed
- [ ] Windows clean install and real camera tests
- [ ] Ubuntu clean install and real camera tests
- [ ] Phone original file import test (older Android compatible route)
- [ ] Both AAMA and ASTM independently checked
- [ ] Both dialects imported in actual licensed PDS 25 and feature/measurement results accepted
- [ ] Physical station reports demonstrate supported accuracy limits
- [ ] RAM/time limits tested or exception approved with evidence
- [ ] Offline operation tested
- [ ] Release artifact hashes and source snapshot verified
- [ ] User manual, limitations, signed status and release decision recorded

If any required checkbox open, status PREVIEW or BLOCKED, not production-ready. Owner can explicitly authorize preview release but do not represent it as passing unrun gates.

## Next-task handoff format
Phase / exact commit / requirement IDs / files touched / tests & outcomes / remaining failures / local evidence request / next concrete task. Agent receiving handoff reads source and docs first, verifies status, fixes only approved target and reports actual changes. Preserve previous working milestones.
