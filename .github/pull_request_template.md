<!--
Two kinds of pull request:

- Into `staging`: ordinary work. Optional; committing straight to `staging` is fine too. Delete the release checklist below and just describe the change.
- Into `main`: a release, always from `staging`. Merge it with a merge commit. Merging publishes the app.
-->

## What this is

## Release checklist (only for `staging` into `main`)

Version:

- [ ] Version bumped in `Cargo.toml` (`[workspace.package]`)
- [ ] `CHANGELOG.md` has an entry for this version with today's date
- [ ] Tests, format and lint pass locally
- [ ] The app was run on Windows and the changes were tried by hand
