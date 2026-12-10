param(
    [string] $Target = 'x86_64-pc-windows-msvc',
    [string] $ReportPath
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Push-Location -LiteralPath $repoRoot
try {
    $tree = @(& cargo tree --locked --offline -p warp --no-default-features --features warp_lite --target $Target --edges normal,no-proc-macro --prefix none --format '{p}')
    if ($LASTEXITCODE -ne 0) {
        throw 'Could not inspect the Lite dependency graph.'
    }
    $packages = @($tree | ForEach-Object {
        if ($_ -match '^([\w-]+) v([^ (]+)') {
            [pscustomobject]@{ Name = $Matches[1]; Version = $Matches[2] }
        }
    } | Sort-Object Name, Version -Unique)
    $removedPackages = @(
        'ai', 'app-installation-detection', 'cloud_object_client', 'cloud_object_models',
        'cloud_object_persistence', 'cloud_objects', 'command-signatures-v2', 'computer_use',
        'aha-reqwest-eventsource', 'cynic', 'eventsource-stream', 'field_mask', 'firebase', 'graphql-ws-client', 'http_client',
        'http_server', 'input_classifier', 'natural_language_detection',
        'lsp', 'managed_secrets_wasm', 'mcp', 'node_runtime', 'onboarding', 'remote_server', 'rmcp',
        'session-sharing-protocol', 'sentry', 'sentry-log', 'warp_multi_agent_api', 'warp_web_event_bus',
        'voice_input', 'warp_files', 'warp_graphql', 'warp_graphql_schema',
        'warp_isolation_platform', 'warp_js', 'warp_managed_secrets', 'warp_multi_agent_client',
        'warp_ripgrep', 'warp_server_auth', 'warp-workflows', 'warp-workflows-types', 'warp_server_client', 'websocket'
    )
    $removedServices = '^(aws-(config|credential-types|runtime|sdk-.+|sigv4|smithy-.+|types)|tantivy(-.+)?|tink-.+|hpke|git2|libgit2-sys|aws-lc(-rs|-sys)?|rustls|tokio-rustls|hyper-rustls|candle-.+|ort(-sys)?|tokenizers|rquickjs(-.+)?|opentelemetry-otlp|mermaid_to_svg|syntect|html5ever|markup5ever|ipynb)$'
    $parserSupport = @('arborium-highlight', 'arborium-theme', 'arborium-tree-sitter')
    $unexpected = @($packages | Where-Object {
        $_.Name -in $removedPackages -or $_.Name -match $removedServices -or (
            $_.Name.StartsWith('arborium-') -and $_.Name -notin $parserSupport
        )
    })
    $report = [ordered]@{
        target = $Target
        runtime_package_count = $packages.Count
        unexpected_packages = $unexpected
        verified_at_utc = [DateTime]::UtcNow.ToString('o')
    }
    if ($ReportPath) {
        $report | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $ReportPath -Encoding utf8
    }
    if ($unexpected.Count -gt 0) {
        throw "Lite includes removed service dependencies: $(($unexpected.Name | Sort-Object -Unique) -join ', ')"
    }
    [pscustomobject]$report
} finally {
    Pop-Location
}
