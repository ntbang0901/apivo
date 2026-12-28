# Installs the latest apivo on Windows 10 and 11, for the current user:
#   irm https://ntbang0901.github.io/apivo/install.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell downloads many times slower while it draws the progress bar.
    $ProgressPreference = 'SilentlyContinue'
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'apivo needs 64-bit Windows.' }

    $latest = Invoke-RestMethod 'https://ntbang0901.github.io/apivo/updates/latest.json' -UseBasicParsing
    $url = $latest.platforms.'windows-x86_64'.url
    if ("$url" -notlike 'https://github.com/ntbang0901/apivo/releases/download/*') { throw 'The latest release has no file for Windows.' }
    $name = $url.Split('/')[-1]
    $folder = Join-Path ([IO.Path]::GetTempPath()) "apivo-$([guid]::NewGuid())"
    New-Item -ItemType Directory $folder | Out-Null
    try {
        Write-Host "Downloading apivo $($latest.version)"
        $setup = Join-Path $folder $name
        $sums = Join-Path $folder 'SHA256SUMS.txt'
        Invoke-WebRequest $url -OutFile $setup -UseBasicParsing
        Invoke-WebRequest ($url.Substring(0, $url.LastIndexOf('/')) + '/SHA256SUMS.txt') -OutFile $sums -UseBasicParsing
        $line = Get-Content $sums | Where-Object { $_.EndsWith("  $name") }
        if (-not $line -or $line.Split(' ')[0] -ne (Get-FileHash $setup -Algorithm SHA256).Hash) {
            throw 'The download does not match its checksum. Nothing was installed.'
        }
        Write-Host 'Installing'
        $run = Start-Process $setup -ArgumentList '/P' -Wait -PassThru
        if ($run.ExitCode -ne 0) { throw "The installer stopped with code $($run.ExitCode)." }
        Write-Host "Installed apivo $($latest.version). Open it from the Start menu."
    }
    finally { Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
