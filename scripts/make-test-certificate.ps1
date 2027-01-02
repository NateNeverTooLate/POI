<#
.SYNOPSIS
  Makes a SELF-MADE code-signing certificate for testing the signing steps.
.DESCRIPTION
  Windows does not trust this certificate, so files signed with it still show "Unknown
  publisher" on every PC. It only proves the signing pipeline works. Use it together with
  $env:POI_SIGN_SKIP_VERIFY = '1'. Never give this certificate to other people.
#>
param([string]$Name = 'POI test signing', [string]$Password = 'poi-test')
$ErrorActionPreference = 'Stop'
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=$Name" -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(1)
$out = Join-Path (Get-Location) 'poi-test-signing.pfx'
$secure = ConvertTo-SecureString -String $Password -Force -AsPlainText
Export-PfxCertificate -Cert $cert -FilePath $out -Password $secure | Out-Null
Write-Host "Wrote $out (password: $Password)"
Write-Host 'Use it like this:'
Write-Host "  `$env:POI_SIGN_PFX = '$out'; `$env:POI_SIGN_PFX_PASSWORD = '$Password'; `$env:POI_SIGN_SKIP_VERIFY = '1'"
Write-Host '  .\scripts\build-release.ps1'
