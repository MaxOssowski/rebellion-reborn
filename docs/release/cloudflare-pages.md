# Publishing the own-data build to Cloudflare Pages

Owner decision 2026-12-21: the public own-data build (the engine alone, no
original game files; decision 2026-11-25) is hosted on Cloudflare Pages and
published only from a version tag or a manual run of
`.github/workflows/release.yml`, never from every push to `main`.

## What the workflow does

1. Builds `scripts/package-web.sh --own-data <version>` from a clean tree
   with the pinned wasm-opt (binaryen version_133). A tag `v1.0` gives
   version `v1.0`; a manual run gives `main-<short commit>`.
2. Unpacks the zip into an empty folder, checks `SHA256SUMS`, refuses any
   file other than `index.html`, `gl.js`, `open-rebellion.wasm`,
   `LICENSE.txt`, `THIRD_PARTY_LICENSES.txt` and `SHA256SUMS`, and refuses
   files over 25 MiB (the Pages limit).
3. Boots the folder in Chrome with `tools/interface-parity/clean-boot.mjs`.
4. Keeps the zip, screenshots and console as the run's artifact.
5. Adds a small `404.html`. Without it Cloudflare Pages answers every
   missing path with `index.html` and status 200, and the page would take
   that answer for `data/runtime.orpk` (found by `own-data.mjs` on the
   first publish, 2026-12-21).
6. Creates the Pages project if it is missing, then uploads the folder
   with `wrangler pages deploy` (version pinned in the workflow) to the
   production branch `main` of the Pages project.

No game data, `runtime.orpk` or movie can reach the upload: the package
script and step 2 both refuse them.

## One-time setup (owner)

1. Nothing to create by hand: the workflow's first run creates the Pages
   project `rebellion-reborn` (production branch `main`) when it is missing.
   Another name works if the repository variable `CLOUDFLARE_PAGES_PROJECT`
   holds it. Everything below can be done from a phone's browser.
2. Create an API token with only **Account > Cloudflare Pages > Edit** for
   that account (My Profile > API Tokens > Create Custom Token).
3. In GitHub, Settings > Secrets and variables > Actions, add the secrets
   `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` (the account id is the
   32-character part of the dashboard's address after
   dash.cloudflare.com/). They may also live in the `production` environment, which
   the job uses; a protection rule there makes every publish wait for the owner's approval.

Credentials never go in Git (CLAUDE.md).

## Publishing

- A version: `git tag v1.0 && git push origin v1.0`.
- Without a tag: Actions > Release > Run workflow.

Without the secrets the run stops at its first step and names the missing
ones; nothing is built or uploaded.

## After a publish

- Run `own-data.mjs` against the deployed URL in Chromium and Firefox
  (roadmap, v1.0).
- Rollback: Cloudflare dashboard > the project > Deployments > an earlier
  deployment > Rollback, or rerun the workflow on an earlier tag.
