# Publishing Calepin on Google Play: the step-by-step guide

For Jonathan. Same path as Jasette (`../Jasette/android/play/GUIDE.md`),
shorter: Calepin has no foreground service, no sensitive permission, no
third-party service and no login. Everything to copy-paste is ready in this
folder:

| File | Contents |
|---|---|
| `FICHE.md` + `metadata/android/<language>/` | title, descriptions, release notes, icon, banner, 8 phone screenshots per language |
| `FORMULAIRES.md` | answers for all the « App content » forms (Data safety included, with the reasoning) |
| `captures/README.md` | how the screenshots were made (emulator + made-up data), and how to redo them |

No `RISQUES.md`: nothing in Calepin sits close to a Play policy the way
Jasette's bridges did. The few points to watch are at the end of
`FORMULAIRES.md` (§ 14).

The AAB: `.cache/paquets/calepin-<version>.aab` (outside git), built with
`android/compiler.sh --release` (it also makes the signed website APK). It is
signed with `signing/calepin-release.jks` (alias and passwords in
`signing/calepin-release.properties`): that key is the **upload key**.
Checked on `calepin-0.1.0.aab`: `ca.calepin`, versionName 0.1.0,
**versionCode 100**, minSdk 26, targetSdk 36, 4 permissions (INTERNET,
ACCESS_NETWORK_STATE, ACCESS_WIFI_STATE, CHANGE_WIFI_MULTICAST_STATE), the
only native library (`libandroidx.graphics.path.so`) is 16 KB-aligned.

---

## Step 0: before you start (5 min)

1. **Reuse your Play Console developer account**, the one created for
   Jasette. Do **not** create a second account: one person, one personal
   account (a second one can get both terminated). Identity, device and
   phone verification, and the US$25 fee are already done there: nothing
   to pay again.
   - If the Jasette account was never finished: follow Jasette's GUIDE,
     step 1 (Google account you keep for life, « Yourself » account type,
     developer name « Jonathan Guernon », US$25, ID verification, Play
     Console app on the phone for device verification).
2. Check that the **privacy policy pages are online** (being written):
   <https://jonathanguernon.net/calepin/confidentialite.html> and
   <https://jonathanguernon.net/calepin/privacy.html>. On December 11, 2026
   they still answered 404, and `https://jonathanguernon.net/calepin/` too.
   Google checks the URL when you submit. What the policy must say so it
   matches the Data safety form: `FORMULAIRES.md` § 1.
3. Have ready: the public **contact email** for the listing.

## Step 1: create the app (10 min)

Console › **Create app**:

- Name: **Calepin**
- Default language: **French (Canada) – fr-CA**
- App or game: **App**
- Free or paid: **Free**
- Check both declarations (Developer Program Policies, US export laws).

The package name is not asked here: the first AAB uploaded sets it
(`ca.calepin`), for good.

## Step 2: Play App Signing (5 min)

Console › Test and release › **App integrity › App signing**.

Same decision as Jasette (December 3, 2026): **keep the key that Google
generates**. Play enables it automatically for a new app; your
`signing/calepin-release.jks` becomes the **upload key**, registered by the
first AAB you upload. Never press « Change key ».

Consequence: a phone that has the **website APK** (signed with your key)
cannot update to the Play version: uninstall first. Warning: uninstalling
erases the notes on that phone. Export a .zip first (Réglages › Exporter
tout…), or make sure it is synced with your Calepin server, then reinstall
from Play and re-import / re-pair. **Your Galaxy Fold holds real notes: do
this one carefully.**

**Back up** `signing/calepin-release.jks` and
`signing/calepin-release.properties` off this computer (encrypted USB key +
password manager). A lost upload key can be reset by Google (Console ›
App signing › request an upload key reset).

## Step 3: fill in « App content » (30 min)

Console › Monitor and improve › **Policy and programs › App content**.
Each card, with `FORMULAIRES.md`:

1. Privacy policy (§ 1)
2. App access: everything works without login (§ 4)
3. Ads: no (§ 3)
4. Content rating, IARC questionnaire (§ 5)
5. Target audience: 18 and over (§ 6)
6. News apps: no (§ 7)
7. Data safety: no data collected or shared (§ 2: read the reasoning)
8. Government apps: no (§ 8)
9. Financial features: none (§ 9)
10. Health: no (§ 10)

No foreground service and no sensitive permission: those two cards
should not appear (§ 12, § 13). If the Console asks for something else
(new card in 2027), the general rule is in § 14.

## Step 4: the Play Store listing (20 min)

Console › Grow users › **Store presence › Main store listing**:

1. Copy `metadata/android/fr-CA/title.txt`, `short_description.txt` and
   `full_description.txt`.
2. Upload `images/icon.png` (512 × 512) and `images/featureGraphic.png`
   (1024 × 500).
3. Phone screenshots: the 8 files of `images/phoneScreenshots/`, in
   order (01 to 08). Tablets: optional, skip for now.
4. **Manage translations › Add › English (United States)**: same thing
   with `metadata/android/en-US/`.
5. **Store settings**: category **Productivity**, tags, contact email,
   website (table in `FICHE.md`).

## Step 5: internal testing, your own phone (15 min)

Console › Test and release › Testing › **Internal testing**:

1. **Testers**: create a list with your Gmail address. Copy the **opt-in
   link**.
2. **Create new release** → upload `.cache/paquets/calepin-0.1.0.aab`.
   Release name: `0.1.0`. Notes: paste `changelogs/100.txt` (fr-CA and
   en-US).
3. Save → Review → **Start rollout to internal testing**.
4. Install it **from the Play Store** on a phone that does not have the
   website APK (a spare phone, or a second Android user), or follow the
   export/uninstall precaution of step 2.
5. Check: write a note, a list → tasks, « demain 17 h » in the Due tab, a
   password, a picture; then pair with your Calepin server
   (Réglages › Synchro) and check the notes arrive on the computer.

For later versions: bump `version` in `Cargo.toml` (the versionCode
follows: 0.1.1 → 101, 0.2.0 → 200, 1.0.0 → 10000), then
`android/compiler.sh --release`, and add `changelogs/<versionCode>.txt` in
both languages.

## Step 6: closed testing, 12 testers for 14 days

> **For new personal accounts**, the rule is still in force in
> December 2026 ([Play help](https://support.google.com/googleplay/android-developer/answer/14151465)):
> before production, you need a **closed test with at least 12 testers
> opted in continuously for at least 14 days**. A tester who opts out then
> comes back restarts their 14-day count.
>
> Google words it per app (« to test their apps … run a closed test for
> their app »): count on doing it **again for Calepin**, even if Jasette
> already passed. The Dashboard says it: if « Apply for production » is
> greyed out with the 12 × 14 counter, it applies. **Reuse Jasette's
> testers** (same Google Group or list): they just need the new opt-in
> link. Aim for 15 to have some margin; each one needs an Android phone
> with Android 8 or later.

Console › Testing › **Closed testing** › « Alpha » track (or create one):

1. Testers: an **email list** (12 minimum, aim for 15) or a **Google
   Group** (simpler: they join it themselves).
2. Countries: Canada (+ United States, France…).
3. Create a release → **reuse the AAB** from the internal track (« Add
   from library ») → **Send for review**. Google's first real review for
   Calepin: a few days.
4. Once the review passes, send the **opt-in link**. Each tester: opens
   the link with their Google account, clicks « Become a tester », installs
   from Play, and **does not opt out** for 14 days. Ask them to really use
   it (notes, tasks, due dates, a picture): Google looks at activity and
   asks about it at the next step.
5. Fix what they report; new versions during the test do not reset the
   counter. Write down what you fixed thanks to them.

## Step 7: apply for production

After 14 days with at least 12 testers, Dashboard › **Apply for
production**. Answer honestly:

- How you recruited the testers: family, friends, Jasette's testers.
- What they tested: notes, hashtags and folders, lists turned into tasks,
  due dates, hidden passwords, pictures, export, sync with a Calepin server
  (for those who have a Linux computer).
- What you fixed thanks to them.
- Who it is for: people who want a simple notebook with tasks, without an
  account or a cloud, and who sync their own devices.

Answer in about 7 days.

## Step 8: production

Console › **Production** › Create new release → AAB from the library →
countries → **staged rollout** (start at 20%) → Send for review. Once it
passes, Calepin is public.

Then:
- on jonathanguernon.net/calepin, the official « Get it on Google Play »
  badge (rules: <https://play.google.com/intl/fr/badges/>);
- watch **Android vitals › Crashes and ANRs** (Calepin sends no crash
  report of its own: vitals are the only source);
- reply to reviews.

## If Google rejects it

| Rejection | What to do |
|---|---|
| Data safety inconsistent with the policy | Align the policy page with `FORMULAIRES.md` § 1, or switch the form to the fallback in § 2 |
| Privacy policy URL unreachable / not a policy | Publish the page, check it opens without login, resubmit |
| Metadata (screenshots, description) | Remove what the reviewer cites; the screenshots are real app screens with made-up data, say so in the appeal |
| App access | Point to § 4: no login, sync is optional |

You can **appeal** once per decision (Console › Policy inbox). Never create
a second account to get around a rejection.

## Outside Play, good to know

Android **developer verification** (2026-2027) also covers the website APK:
register `ca.calepin` in the same Console (« Android developer
verification » section), as for `ca.jasette`.
