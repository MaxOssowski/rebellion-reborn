# The gate batch on the owner's machine (self-hosted runner)

Owner decisions 2026-12-21 (tracker platform item 6, option B): the full
gate batch (`tools/interface-parity/batch/batch.sh`) runs on a GitHub
Actions runner on the owner's machine, under the owner's account, every
night when `main` changed since the last green batch, and by hand. Only
text goes back to GitHub. The hosted checks that need no game files stay in
`.github/workflows/ci.yml`.

## What runs

`.github/workflows/gates.yml`, on the runner labelled `rebellion-gates`:

1. On the nightly schedule (23:30 UTC), stops at once when `main` is the
   commit of the last green batch.
2. Checks out `main` into the runner's own work folder, keeping `target/`
   between runs (`clean: false`). The owner's working tree is never
   written.
3. Waits, up to 3 hours, while another batch runs on the machine (a batch
   runs alone).
4. `batch/runner-prep.sh` links the inputs that are not in Git from the
   owner's tree read-only (`data/base`, `data/sounds`, `.artifacts/a0-vm`,
   `.artifacts/interface-parity/a0`), copies `web/data` once, builds the
   browser build with `scripts/build-wasm.sh` and installs the harness.
5. Runs the batch, then `batch/summarize.py` writes the results table to
   the run's summary and fails the run unless every part and gate passed
   and the batch reached ALLDONE and BATTLEDONE.

Screenshots and logs stay in the runner's work folder
(`target/claude-tmp`, `.artifacts/interface-parity`); the batch prunes gate
runs older than 3 days there.

## Safety

- The workflow has no `push` or `pull_request` trigger: only the schedule
  and Run workflow, which run `main`.
- A fork's pull request could still edit a workflow to ask for this runner.
  The repository therefore requires approval of workflow runs from every
  outside contributor (Settings > Actions > General > "Require approval for
  all external contributors"). Never approve a run from a fork that touches
  `.github/workflows/` without reading it.
- The runner acts with the owner's account: it can read the home folder.

## Machine needs

What `batch.sh` lists (Chromium of the manifest's version, Firefox, the
original install, the A0 captures), plus about 60 GB of disk for the
runner's own `target/` and gate output.

## Install (once)

```
mkdir -p ~/actions-runner && cd ~/actions-runner
# Download and check the runner release named on
# https://github.com/actions/runner/releases (linux-x64).
./config.sh --url https://github.com/MaxOssowski/rebellion-reborn \
  --token <registration token> --name rebellion-gates-<host> \
  --labels rebellion-gates --work _work --unattended
```

The registration token comes from Settings > Actions > Runners > New
self-hosted runner, or `gh api -X POST
repos/MaxOssowski/rebellion-reborn/actions/runners/registration-token`.
It is short-lived and never stored. The runner then runs as a systemd user
service (`~/.config/systemd/user/rebellion-gates-runner.service`, running
`~/actions-runner/run.sh`; linger is on, so it runs without a login).

## Stop or remove

- Pause: `systemctl --user stop rebellion-gates-runner`.
- Remove: `./config.sh remove --token <removal token>` in
  `~/actions-runner`, then delete the service file.
