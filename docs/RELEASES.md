# Publishing POI releases

The source repository is public, so releases are published in the same repository and installed copies of POI find them without logging in. No token or extra repository is needed: the workflow uses the `GITHUB_TOKEN` GitHub provides to every run.

## Each release

1. Run `scripts\bump-version.ps1 -Version 0.8.7`, commit and push.
2. **Actions → Build POI (Windows installer) → Run workflow**. Enter the tag `v0.8.7` (or leave it empty to use the app version).
3. The installer, portable zip and checksums appear under **Releases**. Installed copies see the update the next time they start.

## One setting to check

**Settings → Actions → General → Workflow permissions** must be **Read and write permissions**, otherwise the publish step cannot create the release.

## Notes

- Each release needs a higher version than the last, or installed copies will not see it as an update.
- POI is licensed under the **GPL-3.0**. A public repository means everyone who receives the programs can also get the matching source.
- Free GitHub accounts have a monthly allowance of Actions minutes for private repositories; public repositories are not limited this way.
