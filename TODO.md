Prefix: EDIT
Next: 13
### EDIT-9 · P3 · The save symlink test fails when TMPDIR is relative

- **Area:** test isolation
- **Where:** src/file_io.rs:1269 (test_write_keeps_mode_and_follows_symlink), src/file_io.rs:1703 (scratch_dir builds on std::env::temp_dir)
- **Problem:** With TMPDIR=.work/tmp, test_write_keeps_mode_and_follows_symlink fails with ENOENT: its symlink target includes the relative temporary directory and is interpreted relative to the link's parent. scratch_dir (src/file_io.rs:1703) still builds on std::env::temp_dir without absolutizing, so the failure is unchanged. The long-path status clipping recorded in DSLP-6 was since fixed by PR #36, so that motive for the relative scratch path no longer applies.
- **Recommendation:** Build the symlink fixture from an absolute target or a target relative to the link's parent, and check that the fixture points to the file before exercising save.
- **Fix with:** test-audit
- **Effort:** S

### EDIT-10 · P3 · Establish representative editor performance and attribution evidence

- **Area:** benchmarks
- **Where:** benches/bench.rs, benches/baseline.json, docs/benchmarks.md
- **Problem:** Component workflows lack end-to-end startup and terminal latency, correctness and completed-work oracles, representative fixture diversity, host-gated interleaved comparisons, and process-wide CPU, memory and I/O attribution. The checked-in baseline names differ from the present harness and no gate compares it. No performance regression is demonstrated.
- **Recommendation:** Add a PTY startup and edit journey with output checks; establish matched interleaved baselines and a host gate, and document separate sampling, allocation and syscall profiling for attribution.
- **Fix with:** bench-pyramid
- **Effort:** L

### EDIT-11 · P3 · The split-escape PTY test is timing-sensitive on hosted macOS

- **Area:** tests
- **Where:** tests/e2e/movement.rs:4 (split_escape_sequence_moves_right_before_typing)
- **Problem:** The DSLP-8 regression writes ESC, sleeps 20 ms, then writes `[CX`. On hosted macOS CI (run 44649416152, PR #39) it saved `[CXabc` instead of `aXbc`: the editor flushed ESC on its bare-Escape timeout (100 ms at the time; widened to 250 ms in src/editor.rs:31 by 63e47cc, which left the test itself unchanged), so the runner delayed the second write past the window. Locally and on #38's CI it passed. The test still asserts a wall-clock race, so a loaded runner can fail it without a product defect.
- **Recommendation:** Make the fragment boundary deterministic without a wall-clock race, for example by waiting until the editor has consumed the lone ESC before the second write, or by exercising the reader with a controllable timeout below the PTY layer; keep a test that fails on the pre-DSLP-8 read-boundary flush.
- **Fix with:** deslop
- **Effort:** S

### EDIT-12 · P3 · Terminal version output omits the owned maintainer footer

- **Area:** Owned-tool CLI
- **Where:** `src/main.rs` (Invocation::Version prints `e <version>` with no footer, run() ~line 202); `tests/help.rs` (built_binary_help_has_owned_tool_footer pins footer-absent `--version` output); https://github.com/joshuarli/usr/blob/d90ae42ca55055ff4a665b861168ac77ee87feb9/dotfiles/base/.agents/standards/design-cli.md#owned-tools
- **Problem:** The provenance-verified macOS installation returned success for `e --version` with stdout on a pseudoterminal. Its version response lacked the exact owned maintainer line. The redirected response also had no footer. Terminal version output is a support discovery path.
- **Recommendation:** Implement both `--version` and the `version` subcommand. Show the same maintainer footer once in both terminal responses. Preserve the existing redirected and structured version formats. Keep `-v` as an alias only where it already means version, and preserve verbose or other meanings elsewhere. Test both required forms on a PTY and under capture. Note: tests/help.rs now pins footer-absent `--version` output, so the fix must update that assertion too.
- **Fix with:** none
- **Effort:** S
