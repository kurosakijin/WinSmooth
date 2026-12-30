function Get-MediaDigest([string]$FilePath) {
    $algorithm = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($FilePath)
    try { [System.BitConverter]::ToString($algorithm.ComputeHash($stream)).Replace('-', '') }
    finally { $stream.Dispose(); $algorithm.Dispose() }
}
$root = Split-Path -Parent $PSScriptRoot
$runtime = Join-Path $root 'target\mpv-0.42'
$zip = Join-Path $runtime 'libmpv.zip'
$expected = '8E5F77430EFC53EF175804BA6618527E3AF0448A0DCABF04D3CC72659D1A6FCE'
$dllHash = '94FB87247732C59915CD59808BC582E843A71C22214B7B6C1E5563AA8149CEF4'
[void][IO.Directory]::CreateDirectory($runtime)
if (!(Test-Path -LiteralPath $zip) -or (Get-MediaDigest $zip) -ne $expected) {
    $uri = 'https://github.com/mpv-player/mpv/releases/download/v0.42.0/libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip'
    Invoke-WebRequest -UseBasicParsing -Uri $uri -OutFile "$zip.partial"
    if ((Get-MediaDigest "$zip.partial") -ne $expected) { throw 'Unexpected libmpv archive' }
    Move-Item -LiteralPath "$zip.partial" -Destination $zip -Force
}
$dll = Join-Path $runtime 'libmpv-2.dll'
if (!(Test-Path -LiteralPath $dll) -or (Get-MediaDigest $dll) -ne $dllHash) {
    tar.exe -xf $zip -C $runtime libmpv-2.dll
    if ($LASTEXITCODE -or (Get-MediaDigest $dll) -ne $dllHash) { throw 'Unexpected libmpv library' }
}
Copy-Item -LiteralPath $dll -Destination (Join-Path $root 'target\release\libmpv-2.dll') -Force
