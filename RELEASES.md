# Publishing POI releases with a private source repository

The source repository can stay private. Installed copies of POI cannot log in to GitHub, so they look for updates in a
second, **public** repository that holds only the finished downloads: `NateNeverTooLate/POI-releases`.

## One-time setup

1. Create a new **public** repository named `POI-releases` (an empty README is fine). Turn on **Issues** if you want bug reports there.
2. Create a token for publishing: GitHub → **Settings → Developer settings → Personal access tokens → Fine-grained tokens → Generate new token**.
   - Resource owner: your account. Repository access: **Only select repositories → POI-releases**.
   - Permissions: **Contents: Read and write**. Set a long expiry.
3. In the private **POI** repository open **Settings → Secrets and variables → Actions → New repository secret**, name it `RELEASES_TOKEN`, paste the token.

## Each release

1. Run `scripts\bump-version.ps1 -Version 0.8.2`, commit and push.
2. **Actions → Build POI (Windows installer) → Run workflow** with tag `v0.8.2`.
3. The installer, portable zip and checksums appear under Releases in `POI-releases`. Installed copies see the update.

## Notes

- Copies of POI installed **before** this change look for updates in the private repository and cannot see new releases. Install the newest `POI-Setup.exe` once by hand.
- POI is licensed under the **GPL-3.0**. If you give the programs to other people, they are entitled to the source code of the version they received. Keeping the repository private is fine for personal use; for sharing, publish the source or provide it on request.
- Private repositories get a limited number of free Actions minutes each month, and Windows runners use them at twice the rate.
