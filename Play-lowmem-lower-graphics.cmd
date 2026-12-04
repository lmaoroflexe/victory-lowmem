@echo off
rem Example launcher of the low-memory fork (see LOWMEM.md): Play-lowmem-compatibility.cmd plus the title's own graphics lowered.
rem UNPROVEN: the fifteen fields set through VICTORY_GAME_SETTINGS have no known names and no measured gain yet.
rem They only fit build 1.0.2.1 of the title. Take the VICTORY_GAME_SETTINGS part out if anything looks wrong.
rem Build first: cargo build --release -p victory
if not defined VICTORY_GAME_DIR set "VICTORY_GAME_DIR=%~dp0..\game"
if not exist "%VICTORY_GAME_DIR%\game_scarlett_master.exe" (
  echo The title was not found in "%VICTORY_GAME_DIR%". Set VICTORY_GAME_DIR to its folder.
  pause
  exit /b 1
)
"%~dp0target\release\victory.exe" play "%VICTORY_GAME_DIR%\game_scarlett_master.exe" --set VICTORY_PIPELINE_WAIT_MS=25 --set VICTORY_PIPELINE_LOWEST=0 --set VICTORY_SLOT_EVICT=0 --set VICTORY_POOL_SMALL=1 --set VICTORY_PREFETCH_COLD=0 --set VICTORY_BLOCK_ROOM_MB=192 --set VICTORY_TRIM=1 --set VICTORY_TRIM_MB=1200 --set VICTORY_LOW_SHADOWS=2 --set VICTORY_LOW_VOLUMETRIC=1 --set VICTORY_LOD_SCALE=0.35 --set VICTORY_SMALL_CULL=2 --set VICTORY_GRASS_SHADOWS=0 --set VICTORY_SHADOW_EXTRAS=0 --set VICTORY_TREE_TESS=0 --set VICTORY_TESS_LOW=1 --set VICTORY_VOLUMETRIC_QUALITY=0 --set VICTORY_TREE_QUALITY=0 --set VICTORY_GAME_SETTINGS=6c=0,7c=0,88=0,8c=0,a4=0,b0=0,b8=0,110=0,118=0,12c=0,130=0,15c=0,168=0,19c=0,214=0
