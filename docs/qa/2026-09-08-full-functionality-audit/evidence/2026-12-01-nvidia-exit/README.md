# Quitting on NVIDIA: exit before the driver's destructors (2026-12-01)

Fix for the abort found on 2026-11-28
(`../2026-11-28-native-player-orders/README.md`, "Finding: abort at exit
on NVIDIA").

## Setup

- Machine: CachyOS Linux, Hyprland (XWayland), NVIDIA GeForce RTX 3060
  Laptop GPU, driver 620.70.06.
- `quit-run.sh` (this folder) starts `target/release/open-rebellion
  data/base` muted on the real display, presses Escape through `cua-driver`
  (background X11 keys) until the process ends (Escape skips each intro
  film, then quits from the main menu), and records the exit status.
- Before: built from `08bce3e9`, SHA-256
  `95eddea26e8815989b05d06f8a15ee2bf25219f4cc197cf02e584459d450522d`.
- After: the same tree with the fix, SHA-256
  `e1db926a7d97a8a6caf1dd37a24865b21a4495657cd590bb9ebe3857b0f9a9e5`.

## Result

| Run | Binary | Exit status | Last log line |
| --- | --- | --- | --- |
| before-1 | 95eddea2 | 134 (SIGABRT, core dump) | `*** buffer overflow detected ***: terminated` |
| before-2 | 95eddea2 | 134 (SIGABRT, core dump) | `*** buffer overflow detected ***: terminated` |
| after-1 | e1db926a | 0 | `[quit] audio_stopped=true cleanup=complete` |
| after-2 | e1db926a | 0 | `[quit] audio_stopped=true cleanup=complete` |
| after-3 | e1db926a | 0 | `[quit] audio_stopped=true cleanup=complete` |

## Fix

After the quit's own cleanup (music stopped, the `[quit]` line logged),
the Linux build flushes stdout and stderr and ends with the C library's
`_exit(0)` (`leave_now` in `crates/rebellion-app/src/main.rs`). This skips
the exit handlers, among them NVIDIA's EGL destructor, which wrote to the
closed X connection. Nothing after the main loop wrote data: saves are
written when they are made, and the app keeps no buffered writer. Other
platforms and the browser leave the loop as before. On Mesa the exit was
already clean (2026-11-28); the fixed binary on `Xvfb` with Mesa's EGL
also exits with 0 (`[quit] ... cleanup=complete` last).

No unit test: the abort happens only in a real process on the NVIDIA
driver, so the runs above are the check. cargo-mutants generates no mutant
for `leave_now` (it returns `!`).
