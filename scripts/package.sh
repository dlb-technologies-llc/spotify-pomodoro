#!/usr/bin/env bash
# Packs a built spotify-pomodoro.exe into the installer and the files that
# installed copies update from. Runs on Windows (Git Bash) and Linux; needs the
# .NET SDK.
#
#   scripts/package.sh <exe> <version> <output folder> [release notes]
#
# An earlier version already in the output folder gets a small "delta" package
# to update from. TEST=1 packs it as a separate app, "Spotify Pomodoro Test",
# so trying an update leaves the installed app alone.
set -euo pipefail

exe=$1 version=$2 output=$3 notes=${4:-}
id=SpotifyPomodoro title="Spotify Pomodoro"
if [[ -n ${TEST:-} ]]; then
  id=SpotifyPomodoroTest title="Spotify Pomodoro Test"
fi

folder=$(mktemp -d)
trap 'rm -rf "$folder"' EXIT
cp "$exe" "$folder/spotify-pomodoro.exe"

cd "$(dirname "$0")/.."
dotnet tool restore
dotnet vpk "[win]" pack --yes \
  --runtime win-x64 \
  --packId "$id" \
  --packTitle "$title" \
  --packAuthors "DLB Technologies" \
  --aumid "DLB.$id" \
  --packVersion "$version" \
  --packDir "$folder" \
  --mainExe spotify-pomodoro.exe \
  --icon crates/app/assets/icon.ico \
  --shortcuts StartMenuRoot \
  --noPortable \
  --outputDir "$output" \
  ${notes:+--releaseNotes "$notes"}
