# Adapt the pinned, project-local Phoenix library for a user-controlled native host.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$src = '../.tools/phoenix/crates/phoenix-voice/src'
function Set-PhoenixFragment([string]$file, [string]$before, [string]$after) {
    $path = Join-Path $src $file
    $s = Get-Content -Raw -LiteralPath $path
    if ($s.Contains($after)) { return }
    if (!$s.Contains($before)) { throw "Unexpected Phoenix source in $file" }
    Set-Content -LiteralPath $path -Value $s.Replace($before,$after) -Encoding utf8NoBOM
}
Set-PhoenixFragment 'audio/device.rs' 'open_input(input.as_deref(), cap_tx).unzip()' 'if input.as_deref() == Some("bloody:listen-only") { (None, None) } else { open_input(input.as_deref(), cap_tx).unzip() }'
Set-PhoenixFragment 'media/ffmpeg.rs' 'Command::new("ffmpeg")' 'Command::new(std::env::current_exe().expect("application location").parent().unwrap().join("media/bin/ffmpeg.exe"))'
Set-PhoenixFragment 'connection.rs' 'let opus = match frame {' 'if !dave.is_active() { continue; } let opus = match frame {'
Set-PhoenixFragment 'connection.rs' 'VideoOut::Frame(e) => {' 'VideoOut::Frame(e) => { if !dave.is_active() { continue; }'
Set-PhoenixFragment 'media/camera.rs' '    pub fn keyframe_flag(&self)' '    pub fn finished(&self) -> bool { self.thread.as_ref().is_none_or(|t| t.is_finished()) }
    pub fn keyframe_flag(&self)'

