$baseUrl = 'https://raw.githubusercontent.com/baldurk/renderdoc/v1.x'
$outDir = 'helper/include/renderdoc'
mkdir -Force $outDir | Out-Null

$files = @(
    'renderdoc/api/replay/apidefs.h',
    'renderdoc/api/replay/stringise.h',
    'renderdoc/api/replay/rdcarray.h',
    'renderdoc/api/replay/rdcstr.h',
    'renderdoc/api/replay/rdcpair.h',
    'renderdoc/api/replay/rdcdatetime.h',
    'renderdoc/api/replay/resourceid.h',
    'renderdoc/api/replay/version.h',
    'renderdoc/api/replay/capture_options.h',
    'renderdoc/api/replay/replay_enums.h',
    'renderdoc/api/replay/data_types.h',
    'renderdoc/api/replay/control_types.h',
    'renderdoc/api/replay/shader_types.h',
    'renderdoc/api/replay/structured_data.h',
    'renderdoc/api/replay/pipestate.h',
    'renderdoc/api/replay/common_pipestate.h',
    'renderdoc/api/replay/pipestate.inl',
    'renderdoc/api/replay/d3d12_pipestate.h',
    'renderdoc/api/replay/vk_pipestate.h',
    'renderdoc/api/replay/d3d11_pipestate.h',
    'renderdoc/api/replay/gl_pipestate.h',
    'renderdoc/api/replay/renderdoc_replay.h',
    'renderdoc/api/app/renderdoc_app.h'
)

$ok = 0
$fail = 0
foreach ($f in $files) {
    $name = [System.IO.Path]::GetFileName($f)
    Write-Host -NoNewline "  $name ... "
    try {
        $wc = New-Object System.Net.WebClient
        $wc.DownloadFile("$baseUrl/$f", "$outDir/$name")
        Write-Host "OK"
        $ok++
    } catch {
        Write-Host "FAILED: $_"
        $fail++
    }
}

Write-Host ""
Write-Host "Downloaded: $ok OK, $fail failed"
