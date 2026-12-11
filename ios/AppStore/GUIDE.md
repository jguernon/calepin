# Publishing Calepin on the App Store: the step-by-step guide

For Jonathan. Same path as Jasette (`../Jasette/ios/README.md`, « App
Store »), simpler: Calepin has no push notifications, no capability, no
login and no demo server to keep up. Everything to paste is in `FICHE.md`
(this folder); the screenshots are in `captures/`.

| File | Contents |
|---|---|
| `FICHE.md` | name, subtitle, promotional text, keywords, descriptions FR/EN, screenshot list and captions, App Privacy, age rating, export compliance, review notes, checklist, review risks |
| `captures/<fr-CA\|en-US>/legendees/{iphone-6.9,iphone-6.5}/` | the captioned screenshots to upload |

The app: `ca.calepin`, iPhone only (`TARGETED_DEVICE_FAMILY = 1`), iOS 17+,
version from `Cargo.toml` (`CFBundleShortVersionString`, 0.1.0 today),
build = `git rev-list --count HEAD` (`CFBundleVersion`). Displayed as
« 0.1.0 (N) » in Settings › About.

---

## Step 1: prerequisites (already done for Jasette)

1. **Paid Apple Developer Program** membership (US$99/year), team
   **424VAJ2F8A**, the one Jasette uses. Check it is not expired:
   developer.apple.com › Account › Membership details.
2. **The Mac `macminitc`**: Xcode (the version Apple currently requires
   for uploads; from April 2026, Xcode 26 / iOS 26 SDK), XcodeGen in the
   project's `outils/` as for Jasette, and your Apple ID signed in under
   **Xcode › Settings › Accounts** with team 424VAJ2F8A. The ssh builds
   use that account (`-allowProvisioningUpdates`).
3. The **« Apple Distribution »** identity already in the Mac's login
   keychain (created for Jasette). Nothing new to make: automatic signing
   reuses it for `ca.calepin`.
4. Before submitting (not before uploading): the website items in
   `FICHE.md` › « Before submitting » (iPhone FAQ answer, contact email on
   the support page, iOS paragraph in the privacy pages).

## Step 2: register the App ID `ca.calepin` (2 min, or nothing)

Either:

- **Nothing to do**: the first `appstore` build (step 4) runs with
  automatic signing and `-allowProvisioningUpdates`; Xcode registers the
  explicit App ID `ca.calepin` and the App Store profile itself.
- **Or by hand**, if you prefer it there before step 3:
  developer.apple.com › Certificates, Identifiers & Profiles ›
  Identifiers › **+** › App IDs › App › Description « Calepin », Bundle ID
  **Explicit** `ca.calepin`. **No capability** to check (no push, no
  iCloud, no App Groups; alternate icons need none). Register.

The bundle id `ca.calepin` is free on iOS even though Android uses the same
package name: the two stores are separate.

## Step 3: create the app in App Store Connect (5 min)

appstoreconnect.apple.com › **Apps** › **+** › **New App**:

| Field | Value |
|---|---|
| Platforms | **iOS** |
| Name | **Calepin** (if taken: the fallbacks in `FICHE.md`) |
| Primary language | **French (Canada)** |
| Bundle ID | **ca.calepin** (in the list once step 2 is done, by hand or by a first build) |
| SKU | `calepin-ios` (internal, never shown) |
| User access | **Full access** |

If `ca.calepin` is not in the list yet: do step 4 with
`CALEPIN_ENVOYER=non` first (it registers the App ID), or step 2 by hand.

Then, App Information: add the **English (U.S.)** localization (top-right
language menu › Add), category Productivity, privacy URLs per language,
copyright, as in `FICHE.md`.

## Step 4: build and upload (10 to 20 min)

From the Linux PC, in the project folder, in an **interactive terminal**:

```sh
paquets/empaqueter-ios.sh appstore                       # archive, export, check, SEND to App Store Connect
CALEPIN_ENVOYER=non paquets/empaqueter-ios.sh appstore   # archive and export only, nothing sent
```

What happens:

1. The script copies `ios/` to the Mac, waits for other builds to finish,
   and runs the Mac-side build under `caffeinate`.
2. Over ssh the Mac's login keychain is locked: the script asks for the
   **Mac's session password** (`ssh -t`, `security unlock-keychain`). Type
   it yourself.
3. `xcodebuild archive` (Release, `DEVELOPMENT_TEAM=424VAJ2F8A`,
   `CODE_SIGN_STYLE=Automatic`, `-allowProvisioningUpdates`), then
   `-exportArchive` with `method` `app-store-connect`: a distribution-signed
   `Calepin.ipa`, checked (bundle id, version, build) before anything is
   sent.
4. Unless `CALEPIN_ENVOYER=non`: the same export with `destination`
   `upload` sends it to App Store Connect with the Mac's Xcode account.

Variables (all optional):

| Variable | Default | Use |
|---|---|---|
| `CALEPIN_VERSION` | `version` in `Cargo.toml` | override the marketing version |
| `CALEPIN_MAC` | `macminitc` | ssh host of the Mac |
| `CALEPIN_EQUIPE` | `424VAJ2F8A` | Team ID |
| `CALEPIN_ENVOYER` | `oui` | `non`: archive and export only |
| `CALEPIN_APPAREIL` | the only paired iPhone | `appareil` mode: identifier or name of the iPhone |
| `CALEPIN_INSTALLER` | `oui` | `appareil` mode: `non` builds without installing |

The other modes, for reference:

```sh
paquets/empaqueter-ios.sh              # ipa (default): unsigned .cache/paquets/calepin-<version>-ios.ipa (AltStore/SideStore)
paquets/empaqueter-ios.sh simulateur   # Debug Calepin.app for the simulator
paquets/empaqueter-ios.sh tests        # unit tests on a throwaway simulator
paquets/empaqueter-ios.sh appareil     # Debug, development-signed, installed on the plugged-in iPhone
paquets/empaqueter-ios.sh appstore     # this step
```

Rules Apple enforces at upload:

- The **version** (`Cargo.toml`) must be **higher than the last approved
  one** (equal is fine while that version is still not approved: new
  builds of 0.1.0 until 0.1.0 is accepted).
- The **build number** (commit count) must be **new for that version**:
  commit something before re-uploading if a build with this number was
  already sent, even a failed one.

After the upload, App Store Connect › Calepin › **TestFlight** shows the
build « Processing » (a few minutes to an hour); an email arrives when it
is ready, or with the ITMS errors if it is refused (see Troubleshooting).

## Step 5: TestFlight, on your own iPhone (10 min)

App Store Connect › Calepin › TestFlight:

1. **Internal Testing › +** › group « Moi » › add yourself (your App Store
   Connect user). Internal testers need no Beta App Review.
2. Export compliance: **nothing to answer**, `Info.plist` declares
   `ITSAppUsesNonExemptEncryption = NO`. If the build shows « Missing
   Compliance », the key did not make it into the build: answer as in
   `FICHE.md` › Export compliance, then fix `Info.plist`.
3. On the iPhone: install **TestFlight** from the App Store, accept the
   invitation (email), install Calepin.
4. Check: a note with #tags, a list → tasks, « demain 17 h » in Échéances,
   a password, a picture, the Timeline scrubber, the icon switch, export
   .zip; then pair with your Calepin server (Réglages › Synchro: its
   Tailscale name + the 6-digit code from the server) and check the notes
   arrive on the computer. Also try the sync screen **without** a server
   reachable: it must fail cleanly (that is what the reviewer will see).

A TestFlight build expires after 90 days.

## Step 6: fill the listing (30 min)

App Store Connect › Calepin › **iOS App 0.1.0** (« Prepare for
Submission »), from `FICHE.md`, in French (Canada) then English (U.S.):

1. **Previews and Screenshots**: iPhone **6.9"** (required): the 9 files of
   `captures/fr-CA/legendees/iphone-6.9/`, in order; then **6.5"**:
   `legendees/iphone-6.5/`. Same with `en-US/` in the English
   localization.
2. **Promotional text, Description, Keywords, Support URL, Marketing URL**.
3. **Build**: « + » › pick the processed build.
4. **General App Information**: copyright « 2026 Jonathan Guernon »; the
   age rating (App Information › Age Rating › Edit: all « None » / « No »,
   result 4+).
5. **App Review Information**: sign-in **not required**, your name, email,
   phone, and the **Notes** block from `FICHE.md` (English).
6. **Version Release**: manual or automatic (step 8).
7. **App Privacy** (left menu): Get Started › « No, we do not collect data
   from this app » › Publish. Privacy Policy URL per language.
8. **Pricing and Availability**: Free, all countries and regions (or at
   least Canada, the United States, France).

## Step 7: submit for review

« Add for Review » › « Submit to App Review ». Review takes about 24 to 48 h
now. Watch the email and App Store Connect › **App Review** messages: a
question about sync or ATS gets the answers in `FICHE.md` (review notes and
« Internal notes: review risks »). Answer in the Resolution Center, in
English, briefly; a rejection there can be appealed (App Review Board) but
usually a clear reply is enough.

## Step 8: after approval

- **Manual release**: « Release This Version » when you want (e.g. after
  updating the site's FAQ and adding the App Store badge).
- **Automatic**: it goes out as soon as it is approved.
- Then: on jonathanguernon.net/calepin, the official « Download on the App
  Store » badge (Apple's marketing guidelines) and the App Store link
  (`https://apps.apple.com/app/id<Apple ID>`; the numeric Apple ID is in App
  Information). Crashes: App Store Connect › TestFlight/Xcode Organizer
  only (Calepin sends no crash report of its own).

## Step 9: next versions

1. Bump `version` in `Cargo.toml` (shared with desktop and Android), commit.
2. `paquets/empaqueter-ios.sh appstore`.
3. App Store Connect › **+ Version or Platform** › iOS › the new version
   number; « What's New » in both languages; pick the build; submit.
4. Screenshots and texts carry over; change them only if the app changed.
   The promotional text can change any time without a review.

---

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `errSecInternalComponent` at codesign | The Mac's login keychain is locked (ssh session). Run from an interactive terminal and type the Mac's password when asked; if it persists, on the Mac: `security unlock-keychain ~/Library/Keychains/login.keychain-db` and check the « Apple Distribution » identity: `security find-identity -v -p codesigning` |
| « No profiles for 'ca.calepin' were found » / « No Account for Team » | The build ran without `-allowProvisioningUpdates`, or Xcode on the Mac is not signed in (Xcode › Settings › Accounts: sign in again, team 424VAJ2F8A, « Download Manual Profiles »). Opening the project once in Xcode on the Mac and building also settles it |
| ITMS-90189 « Redundant Binary Upload » / build number already used | Build number = commit count: make a commit (or wait for the next one) and rebuild. Never reuse a number, even for a rejected build |
| ITMS-90062 « CFBundleShortVersionString must contain a higher version » | 0.1.0 is already approved: bump `version` in `Cargo.toml` |
| ITMS-90717 « Invalid App Store Icon … can't be transparent nor contain an alpha channel » | The 1024 × 1024 icon (main or alternate) has an alpha channel: flatten it on its background color and save without alpha (e.g. ImageMagick `-background '#0b0a10' -alpha remove -alpha off`); the White icon too |
| ITMS-90022 / 90023 / 90032 (missing icon), or Xcode warnings about alternate icons not found | The alternate icon sets are not compiled into the app: the asset catalog must list them (`ASSETCATALOG_COMPILER_INCLUDE_ALL_APPICON_ASSETS = YES`, or `ASSETCATALOG_COMPILER_ALTERNATE_APPICON_NAMES`), and the names passed to `setAlternateIconName` must match the icon set names exactly |
| ITMS-91053 « Missing API declaration » | `PrivacyInfo.xcprivacy` missing or without the reason for an API used (UserDefaults `CA92.1`, file timestamps `C617.1`…) |
| ITMS-90683 « Missing purpose string » | A usage description is missing in `Info.plist` (e.g. `NSLocalNetworkUsageDescription`, or `NSPhotoLibraryAddUsageDescription` if the app saves to Photos) |
| Build « Missing Compliance » in TestFlight | `ITSAppUsesNonExemptEncryption` absent from the built `Info.plist`: answer once by hand (`FICHE.md`), fix the plist for the next build |
| SDK too old (ITMS-90725 or similar) | Update Xcode on the Mac to the version Apple requires |
| Rejected 2.1 « could not test sync » | Reply with the review-notes paragraph: sync is optional and goes to the user's own server; everything else works offline |
