# Installs the native esplender-mcp plugin into Antigravity (%USERPROFILE%\.gemini\config\plugins\esplender-mcp).
param(
    [string]$McpExe = (Join-Path $env:LOCALAPPDATA "esplender-3.6.23-LTS\esplender-mcp.exe")
)

$ErrorActionPreference = "Stop"
$src = Split-Path -Parent $MyInvocation.MyCommand.Path
$dest = Join-Path $env:USERPROFILE ".gemini\config\plugins\esplender-mcp"

if (-not (Test-Path $McpExe)) {
    Write-Warning "esplender-mcp.exe not found at '$McpExe'. Pass -McpExe <path> if installed elsewhere."
}

New-Item -ItemType Directory -Force -Path $dest | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $dest "assets") | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $dest "rules") | Out-Null

Copy-Item (Join-Path $src "plugin.json") (Join-Path $dest "plugin.json") -Force
Copy-Item (Join-Path $src "README.md") (Join-Path $dest "README.md") -Force
Copy-Item (Join-Path $src "assets\logo.svg") (Join-Path $dest "assets\logo.svg") -Force
Copy-Item (Join-Path $src "rules\AGENTS.md") (Join-Path $dest "rules\AGENTS.md") -Force

$cfg = @{
    mcpServers = @{
        "esplender-mcp" = @{
            command = $McpExe
        }
    }
}
$json = ConvertTo-Json -InputObject $cfg -Depth 4
[System.IO.File]::WriteAllText((Join-Path $dest "mcp_config.json"), $json + "`n", (New-Object System.Text.UTF8Encoding($false)))

Write-Host "Installed native Antigravity plugin 'esplender-mcp' to: $dest" -ForegroundColor Green
Write-Host "MCP executable: $McpExe"
Write-Host "Remove any duplicate loose 'esplender-mcp' entry from ~/.gemini/config/mcp_config.json to avoid collisions."
