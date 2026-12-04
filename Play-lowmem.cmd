@echo off
rem Default launcher of the low-memory fork (see LOWMEM.md): the set that played best on the 6 GB card with 16 GB of RAM.
rem It is Play-lowmem-compatibility.cmd plus the lower graphics of Play-lowmem-lower-graphics.cmd and these play settings:
rem   Series S mode, DLSS at its lowest internal size, 2x FSR frame generation, 30 real fps (60 shown), fullscreen,
rem   more card memory kept for render targets and textures, water light off.
rem Settings saved by the F1 menu (resolution, DLSS, frame generation, fps) still win over the options given here.
rem The VICTORY_GAME_SETTINGS part only fits build 1.0.2.1 of the title; take it out if anything looks wrong.
rem Build first: cargo build --release -p victory
if not defined VICTORY_GAME_DIR set "VICTORY_GAME_DIR=%~dp0..\game"
if not exist "%VICTORY_GAME_DIR%\game_scarlett_master.exe" (
  echo The title was not found in "%VICTORY_GAME_DIR%". Set VICTORY_GAME_DIR to its folder.
  pause
  exit /b 1
)
"%~dp0target\release\victory.exe" play "%VICTORY_GAME_DIR%\game_scarlett_master.exe" --series-s --res 1080to1440 --dlss performance --framegen 2 --fg-type fsr --fps 30 --set VICTORY_DLSS_MODE=ultraperformance --set VICTORY_DLSS_PRESET=default --set VICTORY_FULLSCREEN=1 --set VICTORY_PIPELINE_WAIT_MS=25 --set VICTORY_PIPELINE_LOWEST=0 --set VICTORY_SLOT_EVICT=0 --set VICTORY_POOL_SMALL=1 --set VICTORY_PREFETCH_COLD=0 --set VICTORY_BLOCK_ROOM_MB=192 --set VICTORY_TRIM=1 --set VICTORY_TRIM_MB=1200 --set VICTORY_CARD_ROOM_FOR_TARGETS_MB=1536 --set VICTORY_TEXTURE_ROOM_PERCENT=95 --set VICTORY_CARD_STEPS=2 --set VICTORY_INDIRECT_BATCH=2 --set VICTORY_WATER_LIGHT=0 --set VICTORY_LOW_SHADOWS=2 --set VICTORY_LOW_VOLUMETRIC=1 --set VICTORY_LOD_SCALE=0.35 --set VICTORY_SMALL_CULL=2 --set VICTORY_GRASS_SHADOWS=0 --set VICTORY_SHADOW_EXTRAS=0 --set VICTORY_TREE_TESS=0 --set VICTORY_TESS_LOW=1 --set VICTORY_VOLUMETRIC_QUALITY=0 --set VICTORY_TREE_QUALITY=0 --set VICTORY_GAME_SETTINGS=6c=0,7c=0,88=0,8c=0,a4=0,b0=0,b8=0,110=0,118=0,12c=0,130=0,15c=0,168=0,19c=0,214=0
