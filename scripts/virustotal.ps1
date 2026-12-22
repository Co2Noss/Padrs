[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$FilePath,

    [string]$ReleaseTag = '',

    [string]$Repository = ''
)

$ErrorActionPreference = 'Stop'

$maxPolls = 24
$pollSeconds = 20
$releaseNotesMarker = '<!-- virustotal-report -->'

function Add-Summary {
    param([string]$Markdown)

    if (-not [string]::IsNullOrWhiteSpace($env:GITHUB_STEP_SUMMARY)) {
        Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY -Value $Markdown -Encoding utf8
    }
}

function Get-HttpStatusCode {
    param($ErrorRecord)

    try {
        if ($null -ne $ErrorRecord.Exception.Response -and $null -ne $ErrorRecord.Exception.Response.StatusCode) {
            return [int]$ErrorRecord.Exception.Response.StatusCode
        }
    } catch {
        # Fall through to the generic failure path.
    }
    return 0
}

function Update-ReleaseNotes {
    param(
        [string]$Tag,
        [string]$Repo,
        [string]$ReportUrl
    )

    if ([string]::IsNullOrWhiteSpace($Tag) -or [string]::IsNullOrWhiteSpace($Repo)) {
        return
    }

    $body = ''
    try {
        $body = & gh release view $Tag --repo $Repo --json body -q .body 2>$null | Out-String
    } catch {
        Write-Warning "Could not read release notes for $Tag. Skipping notes update."
        return
    }
    if ($LASTEXITCODE -ne 0) {
        Write-Warning "Release $Tag was not found or could not be read. Skipping notes update."
        return
    }
    if ($body -match [regex]::Escape($releaseNotesMarker)) {
        Write-Host "Release notes for $Tag already contain a VirusTotal report link."
        return
    }

    $section = @'

## VirusTotal

[View the VirusTotal report for this build]({0})

{1}
'@ -f $ReportUrl, $releaseNotesMarker

    $tempFile = [System.IO.Path]::GetTempFileName()
    try {
        $newBody = $body.TrimEnd() + "`n`n" + $section.TrimStart("`r", "`n") + "`n"
        Set-Content -LiteralPath $tempFile -Value $newBody -Encoding utf8 -NoNewline
        & gh release edit $Tag --repo $Repo --notes-file $tempFile
        if ($LASTEXITCODE -ne 0) {
            Write-Warning "Could not update release notes for $Tag."
        } else {
            Write-Host "Added the VirusTotal report link to release $Tag."
        }
    } finally {
        Remove-Item -LiteralPath $tempFile -Force -ErrorAction SilentlyContinue
    }
}

$apiKey = $env:VT_API_KEY
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    Write-Warning 'VT_API_KEY secret is not set. Skipping the VirusTotal scan.'
    Add-Summary @'
### VirusTotal scan

Skipped: the `VT_API_KEY` repository secret is not set.
'@
    exit 0
}
$apiKey = $apiKey.Trim()

if (-not (Test-Path -LiteralPath $FilePath -PathType Leaf)) {
    throw "File not found: $FilePath"
}

$file = Get-Item -LiteralPath $FilePath
$sha256 = (Get-FileHash -LiteralPath $FilePath -Algorithm SHA256).Hash.ToLowerInvariant()
$reportUrl = "https://www.virustotal.com/gui/file/$sha256"
$headers = @{ 'x-apikey' = $apiKey }
$uploadUri = 'https://www.virustotal.com/api/v3/files'

Write-Host "Uploading $($file.Name) ($($file.Length) bytes, SHA-256 $sha256) to VirusTotal..."

$upload = $null
for ($attempt = 1; $attempt -le 3; $attempt++) {
    try {
        $upload = Invoke-RestMethod -Method Post -Uri $uploadUri -Headers $headers -Form @{ file = $file }
        break
    } catch {
        $code = Get-HttpStatusCode $_
        if ($code -eq 429 -and $attempt -lt 3) {
            Write-Host "VirusTotal upload is rate limited (HTTP 429). Waiting 60 seconds before retry $($attempt + 1)/3..."
            Start-Sleep -Seconds 60
            continue
        }
        throw "VirusTotal upload failed (HTTP $code): $($_.Exception.Message)"
    }
}

$analysisId = $null
if ($null -ne $upload -and $null -ne $upload.data) {
    $analysisId = $upload.data.id
}
if ([string]::IsNullOrWhiteSpace($analysisId)) {
    throw 'VirusTotal did not return an analysis id.'
}
Write-Host "VirusTotal accepted the file. Analysis id: $analysisId"

$analysis = $null
$completed = $false
for ($poll = 1; $poll -le $maxPolls; $poll++) {
    Start-Sleep -Seconds $pollSeconds
    try {
        $analysis = Invoke-RestMethod -Method Get -Uri "https://www.virustotal.com/api/v3/analyses/$analysisId" -Headers $headers
    } catch {
        $code = Get-HttpStatusCode $_
        if ($code -eq 404 -or $code -eq 429 -or $code -ge 500) {
            Write-Host "VirusTotal analysis is not ready (HTTP $code). Poll $poll/$maxPolls..."
            continue
        }
        throw "VirusTotal analysis lookup failed (HTTP $code): $($_.Exception.Message)"
    }

    $status = $null
    if ($null -ne $analysis -and $null -ne $analysis.data -and $null -ne $analysis.data.attributes) {
        $status = $analysis.data.attributes.status
    }
    Write-Host "VirusTotal analysis status: $status (poll $poll/$maxPolls)"
    if ($status -eq 'completed') {
        $completed = $true
        break
    }
}

if ($completed) {
    $stats = $analysis.data.attributes.stats
    $malicious = if ($null -ne $stats.malicious) { [int]$stats.malicious } else { 0 }
    $suspicious = if ($null -ne $stats.suspicious) { [int]$stats.suspicious } else { 0 }
    $harmless = if ($null -ne $stats.harmless) { [int]$stats.harmless } else { 0 }
    $undetected = if ($null -ne $stats.undetected) { [int]$stats.undetected } else { 0 }
    $total = $malicious + $suspicious + $harmless + $undetected

    Write-Host "VirusTotal result: $malicious malicious, $suspicious suspicious, $harmless harmless, $undetected undetected (of $total engines)."
    Write-Host "Report: $reportUrl"

    Add-Summary (@'
### VirusTotal scan

- **File:** `{0}`
- **SHA-256:** `{1}`
- **Result:** {2} malicious, {3} suspicious, {4} harmless, {5} undetected (of {6} engines)
- **Report:** [{7}]({7})
'@ -f $file.Name, $sha256, $malicious, $suspicious, $harmless, $undetected, $total, $reportUrl)
} else {
    Write-Warning "VirusTotal analysis did not complete after $($maxPolls * $pollSeconds) seconds."
    Write-Host "Report: $reportUrl"

    Add-Summary (@'
### VirusTotal scan

- **File:** `{0}`
- **SHA-256:** `{1}`
- **Status:** analysis did not complete within the polling window; open the report link to refresh it.
- **Report:** [{2}]({2})
'@ -f $file.Name, $sha256, $reportUrl)
}

Update-ReleaseNotes -Tag $ReleaseTag -Repo $Repository -ReportUrl $reportUrl
exit 0
