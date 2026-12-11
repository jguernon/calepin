#!/usr/bin/env bash
# Calepin Android: builds the APK and copies it into ../.cache/.
#   ./compiler.sh               debug APK → ../.cache/calepin-debug.apk
#   ./compiler.sh --tests       also runs the JVM unit tests (testDebugUnitTest)
#   ./compiler.sh --installer   also installs it on the connected device (adb)
#   ./compiler.sh --release     the signed release APK and AAB (Google Play)
#                               → ../.cache/calepin-<version>.apk, calepin-<version>.aab
# Gradle, its caches, the build outputs and the logs all stay in ../.cache.
# Jasette's Gradle cache is reused read-only (GRADLE_RO_DEP_CACHE): same AGP,
# Kotlin, Compose and Haze versions, nothing to download again.
set -euo pipefail
ICI="$(cd "$(dirname "$0")" && pwd)"
PROJET="$(dirname "$ICI")"
CACHE="$PROJET/.cache"
export GRADLE_USER_HOME="$CACHE/gradle"
JASETTE_CACHE="$(dirname "$PROJET")/Jasette/.cache/gradle/caches"
if [[ -d "$JASETTE_CACHE/modules-2" ]]; then
    export GRADLE_RO_DEP_CACHE="$JASETTE_CACHE"
fi

INSTALLER=0
TESTS=0
RELEASE=0
for a in "$@"; do
    case "$a" in
        --installer) INSTALLER=1 ;;
        --tests) TESTS=1 ;;
        --release) RELEASE=1 ;;
        *) echo "option inconnue : $a (--installer, --tests, --release)" >&2; exit 2 ;;
    esac
done

if [[ ! -f "$ICI/local.properties" ]]; then
    echo "sdk.dir=${ANDROID_HOME:-$HOME/Android/Sdk}" > "$ICI/local.properties"
fi
cd "$ICI"
mkdir -p "$CACHE/logs"
TACHES=(assembleDebug)
[[ $RELEASE == 1 ]] && TACHES=(assembleRelease bundleRelease)
[[ $TESTS == 1 ]] && TACHES+=(testDebugUnitTest)
# --project-cache-dir and kotlin.project.persistent.dir: the project's .gradle and
# .kotlin folders go to the cache as well.
./gradlew --console=plain --project-cache-dir "$CACHE/android-gradle" -Pkotlin.project.persistent.dir="$CACHE/android-kotlin" "${TACHES[@]}" 2>&1 | tee "$CACHE/logs/android-build.log"
if [[ $RELEASE == 1 ]]; then
    VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$PROJET/Cargo.toml" | head -1)"
    APK="$CACHE/calepin-$VERSION.apk"
    cp "$CACHE/android-build/app/outputs/apk/release/app-release.apk" "$APK"
    cp "$CACHE/android-build/app/outputs/bundle/release/app-release.aab" "$CACHE/calepin-$VERSION.aab"
    echo "APK : $APK"
    echo "AAB : $CACHE/calepin-$VERSION.aab"
else
    APK="$CACHE/calepin-debug.apk"
    cp "$CACHE/android-build/app/outputs/apk/debug/app-debug.apk" "$APK"
    echo "APK : $APK"
fi
if [[ $INSTALLER == 1 ]]; then
    adb install -r "$APK"
fi
