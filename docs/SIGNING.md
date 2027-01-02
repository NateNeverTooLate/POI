# Stopping the "Windows protected your PC" and "Unknown publisher" warnings

## Why a signature you make yourself does not help

Windows (SmartScreen and the administrator prompt) only shows a publisher name when a program is signed with a certificate that was **issued by an authority Windows already trusts**. Anyone can create a certificate with their own name on it, so Windows does not believe one that only you vouch for. A self-made certificate gives the same "Unknown publisher" warning, and it only looks trusted on a PC where someone has installed it by hand. **Never ask players to install a certificate of yours:** that would let anything you sign act as trusted on their PC.

So the fix is a real certificate, or a signing service that holds one for open-source projects. POI is ready for it: once a certificate is configured, the build signs `poi.exe`, `poi-launcher.exe` and `POI-Setup.exe` automatically, before the zip, the installer and the checksums are made.

## Two separate warnings

1. **"Unknown publisher"** (administrator prompt, file properties). A trusted signature fixes this: your name appears instead.
2. **"Windows protected your PC"** (SmartScreen). A signature is required, but it is not always enough at first. SmartScreen also weighs *reputation*: how many people have run that publisher's files without trouble. A new certificate, or a brand-new file, can still show the warning for a while, and it fades as downloads accumulate. Some certificate types start with good reputation; others earn it. Check the provider's current terms.

## Realistic options (check current prices and rules; they change)

| Option | What it is | Fits you because | Catch |
|---|---|---|---|
| **SignPath Foundation** | A free signing service for open-source projects. You apply; they sign the builds from your public repository | POI is public and GPL-3.0. Free | Publisher shows as *SignPath Foundation*, not you. Approval is theirs. Works through their GitHub action, so it is set up separately from this repo's script |
| **Certum Open Source Code Signing** | A low-cost certificate for open-source authors, issued to you personally after an identity check | Low cost, shows your own name, available to people outside the US and EU | The key lives in a cloud or card service that needs you to be signed in, so you sign on **your own PC**, not on GitHub's machines |
| **A commercial code-signing certificate** (DigiCert, Sectigo and resellers) | A certificate in your name, or your company's | The standard route | Since 2023 the private key must be kept on a hardware token or in a cloud service, so it cannot be exported to GitHub. Costs more. Individuals may have to prove identity in more detail |
| **Azure Trusted Signing** (Microsoft) | A monthly subscription where Microsoft signs for you | Works well with build servers | Open to individuals in only some countries and to organisations in some regions. It may not be open to you; check eligibility |

What I cannot do from here: apply for, buy or hold a certificate on your behalf. That needs your identity documents and your payment.

## Using a certificate with POI

`scripts\build-release.ps1` looks at these settings. If none is set, nothing is signed and the build works as before.

| Setting | Meaning |
|---|---|
| `POI_SIGN_PFX` and `POI_SIGN_PFX_PASSWORD` | A certificate file you can export (`.pfx`) and its password |
| `POI_SIGN_COMMAND` | Any command that signs one file, with `{file}` and `{timestamp}` filled in. Use this for a certificate on a token or in the cloud |
| `POI_SIGN_TIMESTAMP` | Timestamp server. Default `http://timestamp.digicert.com`. Keep a timestamp: the signature stays valid after the certificate expires |
| `POI_SIGN_SKIP_VERIFY` | Skip the "is it trusted?" check. Only for testing with a self-made certificate |

After signing, the script checks each file with `signtool verify /pa`. If the check fails, the build stops instead of shipping a file that still warns.

### On GitHub (certificate you can export)

Add these repository secrets under **Settings → Secrets and variables → Actions**: `SIGN_PFX_BASE64` (the `.pfx` file as base64: `[Convert]::ToBase64String([IO.File]::ReadAllBytes('cert.pfx'))`) and `SIGN_PFX_PASSWORD`. Run the workflow as usual.

### On your own PC (certificate on a token or in the cloud)

Install the Windows SDK (it contains `signtool.exe`), sign in to your certificate provider's program, then in PowerShell from the repository folder:

```powershell
$env:POI_SIGN_COMMAND = 'signtool sign /fd SHA256 /sha1 YOUR_CERT_THUMBPRINT /tr {timestamp} /td SHA256 "{file}"'
.\scripts\build-release.ps1
```

Upload the results from the `dist` folder to your release by hand.

### Testing the pipeline for free

`scripts\make-test-certificate.ps1` makes a **self-made** certificate so you can see signing work end to end. Use it with `POI_SIGN_SKIP_VERIFY=1`. The files it signs will still warn on every other PC, as explained above.

## Until you have a certificate

- Players can choose **More info → Run anyway**. Tell them to check the SHA-256 in `SHA256SUMS.txt` first (the README shows how).
- If Windows Defender flags a file wrongly, submit it at the Microsoft Security Intelligence "Submit a file" page. Reports of false alarms are normally answered within days.
- Keep file names, version numbers and the publisher text the same from release to release. That helps reputation build.
- The installer's built-in uninstaller is not signed separately; that is normal for this kind of installer.
