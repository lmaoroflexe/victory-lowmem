@echo off
rem Compatibility launcher of the low-memory fork (see LOWMEM.md): the memory settings alone, at the game's normal graphics,
rem with no DLSS, frame generation or fps choice of its own. Use it if Play-lowmem.cmd gives trouble on your PC.
rem Build first: cargo build --release -p victory
rem Set VICTORY_GAME_DIR to the folder with your own copy of the title, or edit the next line.
if not defined VICTORY_GAME_DIR set "VICTORY_GAME_DIR=%~dp0..\game"
if not exist "%VICTORY_GAME_DIR%\game_scarlett_master.exe" (
  echo The title was not found in "%VICTORY_GAME_DIR%". Set VICTORY_GAME_DIR to its folder.
  pause
  exit /b 1
)
"%~dp0target\release\victory.exe" play "%VICTORY_GAME_DIR%\game_scarlett_master.exe" --set VICTORY_PIPELINE_WAIT_MS=25 --set VICTORY_PIPELINE_LOWEST=0 --set VICTORY_SLOT_EVICT=0 --set VICTORY_POOL_SMALL=1 --set VICTORY_PREFETCH_COLD=0 --set VICTORY_BLOCK_ROOM_MB=192 --set VICTORY_TRIM=1 --set VICTORY_TRIM_MB=1200
