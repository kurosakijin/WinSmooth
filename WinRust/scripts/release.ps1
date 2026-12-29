# Package locally. -Publish uploads a tagged build to the WinSmooth repository.
param([Parameter(Mandatory)][string]$Version, [string]$Notes, [switch]$Publish)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$repo = 'kurosakijin/WinSmooth'
$env:WINRUST_SIGNING_KEY = Join-Path $HOME '.winsmooth\release-signing.key'
if ($Version -notmatch '^v\d+\.\d+\.\d+$') { throw 'version must look like v0.2.0' }
if ((Get-Content "$root\Cargo.toml" | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value -ne $Version.TrimStart('v')) {
    throw 'Set the package version and update the lockfile before releasing.'
}
if (!(Test-Path -LiteralPath $env:WINRUST_SIGNING_KEY)) { throw 'Missing WinSmooth release key' }
& "$PSScriptRoot\build-all.ps1"
cargo build --release -p winrust-sign; if ($LASTEXITCODE) { throw 'winrust-sign build failed' }
# signed before anything is pushed or tagged: a missing key must not leave a half-made release
$dir = Join-Path $root "target\winsmooth-release-$Version"
[void][IO.Directory]::CreateDirectory($dir)
$exe = Join-Path $dir 'WinSmooth.exe'
Copy-Item "$root\target\release\plugin-launcher.exe" $exe -Force
$sha = {
    param($p)
    $alg = [Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::OpenRead($p)
    try { [BitConverter]::ToString($alg.ComputeHash($stream)).Replace('-', '').ToLowerInvariant() }
    finally { $stream.Dispose(); $alg.Dispose() }
}
# manifest names are the payload.txt names; the asset gets dots for spaces (GitHub would rename it that way anyway)
$lines = @('winrust-manifest 1', "version $Version", "$(& $sha $exe) WinSmooth.exe")
# only WinSmooth.exe is attached (the plugins ride inside it); the manifest lists it alone, which the auto-updater accepts
$manifest = Join-Path $dir 'manifest.txt'
[IO.File]::WriteAllText($manifest, ($lines -join "`n") + "`n", (New-Object Text.UTF8Encoding $false))
& "$root\target\release\winrust-sign.exe" sign $manifest (Join-Path $dir 'manifest.sig')
if ($LASTEXITCODE) { throw 'WinSmooth signing failed' }
$sig = Join-Path $dir 'manifest.sig'
& "$root\target\release\winrust-sign.exe" verify $manifest $sig "$root\winsmooth-update.pub"
if ($LASTEXITCODE) { throw 'The signature does not match this build' }
if (!$Publish) { Write-Output "Verified release in $dir"; return }
$assets = @($exe, $manifest, $sig)
$releaseArgs = @('release','create',$Version,'--repo',$repo,'--verify-tag','--title',"WinSmooth $Version")
if ($Notes) { $releaseArgs += @('--notes',$Notes) } else { $releaseArgs += '--generate-notes' }
& gh @releaseArgs @assets
if ($LASTEXITCODE) { throw 'GitHub release failed' }
