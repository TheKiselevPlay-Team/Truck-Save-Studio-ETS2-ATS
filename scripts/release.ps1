#Requires -Version 7.2
[CmdletBinding()]
param([switch]$Publish)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $repo = 'TheKiselevPlay-Team/Truck-Save-Studio-ETS2-ATS'
    $project = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -or $project.packages.Count -ne 1) { throw 'Invalid Cargo project' }
    $version = $project.packages[0].version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw "Invalid release version $version" }
    $tag = "v$version"
    $sections = (Get-Content -Raw -LiteralPath 'CHANGELOG.md' -Encoding utf8) -split '(?m)^## '
    if ($sections.Count -lt 2) { throw 'No changelog entry' }
    $heading, $notes = $sections[1] -split '\r?\n', 2
    if (($heading -split '\s+')[0] -ne $version -or $notes -notmatch '(?m)^### Что нового\s*\r?\n- \S' -or $notes -notmatch "(?m)^### What's new\s*\r?\n- \S") {
        throw "Write Russian and English release notes for $tag at the top of CHANGELOG.md"
    }
    $dir = Join-Path $project.target_directory 'x86_64-pc-windows-msvc/release'
    $exe = Join-Path $dir 'truck-save-studio.exe'
    $file = Get-Item -LiteralPath $exe
    if ($file.VersionInfo.FileVersion -ne $version -or $file.VersionInfo.ProductName -ne 'Truck Save Studio') {
        throw 'Unexpected release executable. Run packaging.ps1 -BuildOnly first.'
    }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash.ToLowerInvariant()
    $sumFile = Join-Path $dir 'SHA256SUMS.txt'
    Set-Content -LiteralPath $sumFile -Value "$hash  truck-save-studio.exe" -Encoding ascii
    $zip = Join-Path $dir 'truck-save-studio.zip'
    $zipHash = (& "$PSScriptRoot/pack-zip.ps1" -Source $exe -Directory $dir).Hash.ToLowerInvariant()
    $notesFile = Join-Path $dir 'release-notes.md'
    $download = "https://github.com/$repo/releases/download/$tag"
    $body = @(
        "[**Скачать Truck Save Studio $version для Windows x64 · ZIP**]($download/truck-save-studio.zip)"
        ''
        'Распакуйте архив и запустите truck-save-studio.exe. Всё нужное уже внутри. Отдельный EXE в списке файлов используется для встроенного обновления.'
        ''
        'Extract the ZIP and run truck-save-studio.exe. The standalone EXE is for in-app updates.'
        ''
        $notes.Trim()
        ''
        '### Как обновить'
        ''
        'В версии 0.5.0 и выше откройте «Обновления», нажмите «Скачать обновление», затем «Установить и перезапустить».'
        ''
        'Для перехода с версии 0.4.0 и более ранних версий закройте редактор и замените только EXE. Сохраните папки data и backups.'
        ''
        "[Руководство](https://github.com/$repo/blob/$tag/docs/guide.ru.md) · [Контрольная сумма SHA-256]($download/SHA256SUMS.txt)"
        ''
        ('~~~text' + [char]10 + "$zipHash  truck-save-studio.zip" + [char]10 + "$hash  truck-save-studio.exe" + [char]10 + '~~~')
    ) -join [char]10
    Set-Content -LiteralPath $notesFile -Value $body -Encoding utf8NoBOM
    Write-Host "$tag  SHA-256 $hash"
    if (!$Publish) { Write-Output $body; return }

    $commit = git rev-parse HEAD
    if ($LASTEXITCODE -or $commit -notmatch '^[0-9a-f]{40}$') { throw 'Missing Git commit' }
    $dirty = git status --porcelain --untracked-files=normal
    if ($LASTEXITCODE -or $dirty) { throw 'Publish only a clean checkout' }
    $head = gh api "repos/$repo/commits/main" --jq .sha
    if ($LASTEXITCODE -or $head -ne $commit) { throw 'Only the current main commit can be released' }
    $releases = gh api --paginate "repos/$repo/releases?per_page=100" --jq '.[].tag_name'
    if ($LASTEXITCODE) { throw 'Cannot check existing releases' }
    if ($releases -contains $tag) {
        Write-Host "Keeping existing release $tag. Bump Cargo.toml and update CHANGELOG.md for the next release."
        return
    }
    $tags = gh api --paginate "repos/$repo/tags?per_page=100" --jq '.[].name'
    if ($LASTEXITCODE -or $tags -contains $tag) { throw "Cannot safely create tag $tag" }
    gh release create $tag $zip $exe $sumFile --repo $repo --target $commit --title "Truck Save Studio $version" --notes-file $notesFile --latest
    if ($LASTEXITCODE) { throw "Failed to publish $tag" }
    $published = gh api "repos/$repo/releases/tags/$tag" | ConvertFrom-Json
    if ($LASTEXITCODE -or $published.draft) { throw 'Release is not public' }
    foreach ($asset in @($zip,$exe,$sumFile)) {
        $name = Split-Path -Leaf $asset
        $remote = @($published.assets | Where-Object name -eq $name)
        $localDigest = 'sha256:' + (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($remote.Count -ne 1 -or $remote[0].digest -ne $localDigest) { throw "Check uploaded asset $name" }
    }
} finally { Pop-Location }
