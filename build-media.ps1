$ErrorActionPreference='Stop'
& "$PSScriptRoot/media/prepare.ps1"
Set-Location $PSScriptRoot
$env:CARGO_HOME="$PWD\.tools\cargo"
$env:CARGO_TARGET_DIR="$PWD\.tools\media-target"
$env:CARGO_BUILD_JOBS="3"
$env:TEMP="$PWD\.tools"
$env:TMP=$env:TEMP
$vs="C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools"
$vc="$vs\VC\Tools\MSVC\14.44.35207"
$sdk="C:\Program Files (x86)\Windows Kits\10"
$env:LIB="$vc\lib\x64;$sdk\Lib\10.0.26100.0\um\x64;$sdk\Lib\10.0.26100.0\ucrt\x64"
$env:INCLUDE="$vc\include;$sdk\Include\10.0.26100.0\um;$sdk\Include\10.0.26100.0\shared;$sdk\Include\10.0.26100.0\ucrt;$sdk\Include\10.0.26100.0\winrt"
$env:PATH="$vs\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;$vs\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;$vc\bin\Hostx64\x64;$sdk\bin\10.0.26100.0\x64;$env:PATH"
$env:CMAKE_GENERATOR="Ninja"
$env:LIBCLANG_PATH="$PWD\.tools\llvm\bin"

cargo build --offline --locked --release --manifest-path media/Cargo.toml *> .tools/media-release.log
if ($LASTEXITCODE -ne 0) { Get-Content .tools/media-release.log -Tail 25; throw 'Media build failed' }
cargo test --offline --locked --release --manifest-path media/Cargo.toml voice_ *> .tools/voice-tls.log
if ($LASTEXITCODE -ne 0) { throw 'Voice TLS provider test failed' }
Copy-Item .tools/media-target/release/bloodcord_native_062.dll .
Copy-Item .tools/media-target/release/bloodcord_native_062.dll.lib client/native/bloodcord_native_062.lib
