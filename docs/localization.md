# Interface languages

Choose **Edit → Interface Language** and select **Auto (system language)**, **English**,
**Українська**, **Português (Brasil)**, **Deutsch**, **Español (España)**, **Español (Latinoamérica)**, **Español (México)**, **Čeština** (Czech), **Русский**, **Français**, **简体中文**, **繁體中文** (Traditional Chinese), **Italiano**, **한국어** (Korean), **Svenska** (Swedish), **العربية** (Arabic), **Magyar** (Hungarian), **Türkçe** (Turkish), **Ελληνικά** (Greek), **Polski** (Polish), **ქართული** (Georgian), **தமிழ்** (Tamil), **Afrikaans**, **Azərbaycan dili** (Azerbaijani), **Беларуская** (Belarusian), **Български** (Bulgarian), **Català** (Catalan), **Dansk** (Danish), **Eesti** (Estonian), **Suomi** (Finnish), **Filipino**, **Galego** (Galician), **Hrvatski** (Croatian), **Bahasa Indonesia**, **日本語** (Japanese), **Қазақ тілі** (Kazakh), **Кыргызча** (Kyrgyz), **Монгол** (Mongolian), **Bahasa Melayu** (Malay), **Norsk bokmål** (Norwegian), **Nederlands** (Dutch), **Slovenčina** (Slovak), **Soomaali** (Somali), **Shqip** (Albanian), **Српски (ћирилица)** and **Srpski (latinica)** (Serbian), **Kiswahili** (Swahili), **Тоҷикӣ** (Tajik), **O‘zbekcha** (Uzbek), **isiZulu** (Zulu), **বাংলা** (Bengali), **فارسی** (Persian), **Avañe'ẽ** (Guarani), **עברית** (Hebrew), **हिन्दी** (Hindi), **Íslenska** (Icelandic), **ລາວ** (Lao), **Lietuvių** (Lithuanian), **Latviešu** (Latvian), **Македонски** (Macedonian), **मराठी** (Marathi), **नेपाली** (Nepali), **Română** (Romanian), **Slovenščina** (Slovenian), **తెలుగు** (Telugu), **ไทย** (Thai), **اردو** (Urdu), **አማርኛ** (Amharic), **Հայերեն** (Armenian), **မြန်မာ** (Burmese), **ދިވެހި** (Dhivehi), **ខ្មែរ** (Khmer), **پښتو** (Pashto), **සිංහල** (Sinhala) or **Português (Portugal)**.
Amharic, Armenian, Burmese, Dhivehi, Khmer, Pashto and Sinhala need an installed font for their script (Windows and macOS ship one for each except Dhivehi on macOS; on Linux, the Noto Sans package for the script); craft-fonts has no face for them yet. Dhivehi and Pashto are right-to-left.
Hebrew, Hindi, Marathi, Nepali, Bengali, Telugu, Thai, Lao, Persian and Urdu need a font for their script: an installed one (Segoe UI or Arial Hebrew; Nirmala UI or Kohinoor; Leelawadee UI or Thonburi; Noto Sans for the script on Linux) or the craft-fonts face that carries it, which release builds embed. Guarani, like Azerbaijani, needs an installed interface font with its letters ẽ and ỹ. Without one, the interface stays in English and the status line says why. Hebrew, Persian and Urdu are right-to-left and are laid out as Arabic is.
Japanese needs an installed Japanese or CJK font (Yu Gothic or Meiryo on Windows, Hiragino on macOS, IPAGothic or Noto Sans CJK on Linux) or a craft-fonts Japanese face; without one it behaves like Georgian and Tamil below. Azerbaijani needs an installed interface font with the letter ə (Segoe UI, Arial, SF, DejaVu Sans or Noto Sans; egui's bundled faces lack it), as Vietnamese needs one with its letters. Uzbek is written with ‘ (U+2018) for oʻ and gʻ, which every bundled face has.
Georgian needs the Georgian face from the optional craft-fonts build input (release builds embed it; the web version downloads it), and Tamil an installed Tamil font (Nirmala UI on Windows, Tamil Sangam MN on macOS, Noto Sans Tamil on Linux) or the craft-fonts Tamil face; without one the choice is kept, the interface stays in English and the status line says why.
The interface updates without restarting, including the native macOS menus.
The choice is saved with the other interface preferences (`draftcraft.prefs`, beside the theme):
eframe storage on the desktop, browser local storage on the web. Installations without a saved
choice use Auto.

Auto uses the first supported language in the operating system's preferred locales, or the
browser's `navigator.languages` on the web. BCP 47 and POSIX tags select their primary language:
`uk-UA` → `uk`, `de_AT.UTF-8` → `de`, `es-ES` and a bare `es` → `es` (Spain), `es-MX` → `es-MX` (Mexico), `es-419`, `es_AR.UTF-8` and every other region → `es-419` (Latin America), `pt_BR.UTF-8` → `pt-BR`, `pt-PT`, `pt-AO` and `pt_MZ.UTF-8` → `pt-PT`,
`cs-CZ` and `cs_CZ.UTF-8` → `cs`, `it-IT` and `it_CH.UTF-8` → `it`, `ko-KR` and `ko_KR.UTF-8` → `ko`,
`sv-SE`, `sv-FI` and `sv_SE.UTF-8` → `sv`, `hu-HU` and `hu_HU.UTF-8` → `hu`, `tr-TR` and `tr_TR.UTF-8` → `tr`. Chinese also follows its
script or region: `zh-TW`, `zh-HK`, `zh-MO`, `zh-Hant` and `zh_TW.UTF-8` → `zh-TW` (Traditional), any other
`zh` tag → `zh` (Simplified). Serbian follows its script: `sr-Latn` and `sr_RS@latin` → `sr-Latn`, any other `sr` tag → `sr` (Cyrillic). `no` and `nn` select Norwegian Bokmål (`nb`), `tl` Filipino (`fil`), `in` Indonesian (`id`) and `iw` Hebrew (`he`). Unsupported languages fall back to English.
Set `DRAFTCRAFT_LOCALE=cs-CZ` to override the desktop's locale for a launch.
An explicit saved language choice takes precedence over that override.

Automation can select the language through the existing control channel:

```json
{"id":1,"method":"engine.execute","params":{"command":"ui.language","params":{"lang":"cs"}}}
```

The `ui.set` method also accepts `{"interfaceLanguage":"cs"}`. Supported values are `auto`,
`en`, `uk`, `pt-BR`, `de`, `es`, `cs`, `ru`, `fr`, `zh`, `zh-TW`, `it`, `ko`, `sv`, `ar`, `hu`, `tr`, `el`, `pl`, `ka`, `ta`, `bs`, `vi`, `af`, `az`, `be`, `bg`, `ca`, `da`, `et`, `fi`, `fil`, `gl`, `hr`, `id`, `ja`, `kk`, `ky`, `mn`, `ms`, `nb`, `nl`, `sk`, `so`, `sq`, `sr`, `sr-Latn`, `sw`, `tg`, `uz`, `zu`, `bn`, `fa`, `gn`, `he`, `hi`, `is`, `lo`, `lt`, `lv`, `mk`, `mr`, `ne`, `ro`, `sl`, `te`, `th`, `ur`, `am`, `hy`, `my`, `dv`, `km`, `ps`, `si`, `pt-PT`, `es-419` and `es-MX`; invalid values are rejected without changing the current
selection. Resetting palettes keeps the language choice.

## Fonts in the web version

A browser page can't read the fonts installed on the computer, and egui draws the interface's text
itself from font files it holds, so CSS web fonts don't reach it either. The web version
(app.draftcraft.dev) therefore downloads the font a language needs, and only that one:

- **The site serves the fonts.** The deploy (`.github/workflows/web-deploy.yml`) runs
  `cargo xtask web-fonts craft-fonts dist/web`, which copies one Regular craft-fonts face per
  script into `fonts/`, each with its licence file, plus craft-fonts' `ATTRIBUTION.md`, and lists
  them in `index.html` (`<script type="text/plain" id="draftcraft-web-fonts">`).
- **The `.wasm` embeds none** (`crates/fonts/build.rs`), whatever the language.
- **The app downloads on demand.** The web host reads the list at start and gives the app a fetch
  service (`apps/draftcraft-web/src/fonts.rs`). When the interface language (or a chosen related
  fallback language) needs a script the app has no face for, it downloads that one file
  (`crates/ui-egui/src/web_fonts.rs`); the interface stays in English, with a status line saying
  the font is coming, and switches when it arrives. English and the other Latin, Greek and
  Cyrillic languages download nothing.
- **Once per browser.** Each file is named by its craft-fonts SHA-256 (`notosansarabic-63111b5b2e074dd4.ttf`),
  so it keeps its name from one DraftCraft release to the next; the browser and the service worker
  (`sw.js`, which keeps hashed files the page names) keep it, and it is downloaded again only when
  craft-fonts changes the font.
- **Drawing text** gets the downloaded face too, as a fallback for characters its own font lacks.
- **Coverage is still checked.** A face that lacks a letter the catalog uses doesn't count, the
  interface stays in English and the status line says so; so does a failed download.
- **Not served yet:** scripts craft-fonts has no face for (Ethiopic, Armenian, Myanmar, Thaana,
  Khmer, Sinhala), and Chinese, whose only craft-fonts face (Noto Sans CJK) the no-Adobe rule bars.
  These stay in English on the web.

A page without the list (a local `trunk serve`, or a page embedding DraftCraft without the
`fonts/` folder) downloads nothing, and those languages stay in English. To try the fonts locally,
run `cargo xtask web-fonts <craft-fonts checkout> dist/web` after `trunk build`.

## Spanish and Portuguese: Europe and the Americas

Spanish and Portuguese each come in a European and an American catalog, chosen by the system's region:

| Option | Code | Selected by | Written as |
|---|---|---|---|
| Español (España) | `es` | `es-ES`, `es-GQ`, `es-AD`, a bare `es` | Spain's Spanish: ordenador, ratón, *tú* in prompts |
| Español (Latinoamérica) | `es-419` | every other Spanish region (`es-419`, `es-AR`, `es-CO`, `es-US`, …) | neutral Latin American Spanish, Mexican usage where the region differs: computadora, mouse, *usted* in prompts |
| Español (México) | `es-MX` | `es-MX` | an overlay on `es-419`: only the rows where Mexico's usage differs (dona, copia de respaldo); everything else comes from `es-419` |
| Português (Brasil) | `pt-BR` | `pt-BR`, a bare `pt` | Brazil's Portuguese, the Portuguese of the Americas |
| Português (Portugal) | `pt-PT` | `pt-PT` and the other regions outside Brazil (`pt-AO`, `pt-MZ`, …) | European Portuguese: ficheiro, ecrã, utilizador |

An overlay (`i18n::overlay_base`) looks a string up in its own catalog, then in its base's, then falls back to English. To add a
Mexican term, add the row to `es_mx.tsv`; to change it for all of Latin America, change `es_419.tsv`.

## Translation coverage

**The 28 languages added in 2026-11** (af, az, be, bg, ca, da, et, fi, fil, gl, hr, id, ja, kk, ky, mn, ms, nb,
nl, sk, so, sq, sr, sr-Latn, sw, tg, uz, zu) were written by WithShalom (Shalom) with Claude Code, straight from
DraftCraft's English strings, about 1,690 rows each. No other product's translations were used. None has been
reviewed by a native speaker yet; `docs/localization-roadmap.md` lists what to check in each.

**The 17 languages of wave 2** (bn, fa, gn, he, hi, is, lo, lt, lv, mk, mr, ne, ro, sl, te, th, ur) were written the
same way. Seven of them brought new plural rules: Lithuanian and Latvian (three forms), Slovenian (four), Romanian (three,
with "de" from 20), Hebrew (one, two, other), and Icelandic and Macedonian (one for counts ending in 1 except 11).

The catalogs cover command and menu labels, tool groups and tooltips, the Start page,
file and model-space tabs, status controls, object snaps, drafting prompts, property labels,
dialogs, and the About window's controls. The command reference can be searched by English
command ID, English label, or translated label. A missing entry falls back to English and
never fails a build; `cargo xtask i18n` (a step of `cargo xtask ci`) lists each language's.

Czech has 1,202 catalog rows, covering the reference catalog and every marked UI
literal, including Options. Four `menu` entries distinguish menu headings from object/command
labels: **Zobrazení / Pohled**, **Kreslení / Kreslit**, **Kótování / Kóta**, and **Modifikace / Upravit**.
The translation is AI-assisted work by @Losminek, reviewed against Czech desktop and CAD UI
conventions and an independent review pass; it has not yet been proofread by a native speaker.

Korean has **1,235 rows**: 1,229 ordinary labels, four contextual menu headings, and
two single-form count templates. It covers the union of the existing catalogs, including
the Ukrainian reference, the current Czech catalog, Options, prompts, dialogs, and tooltips.
The translations are original, AI-assisted Korean CAD terminology (for example, 도면층,
치수, 모깎기, 모따기, 간격띄우기 and 객체 스냅). Independent native proofreading and
platform-specific layout/IME validation remain follow-up work.

Brazilian Portuguese has 1,447 catalog rows and also covers the reference catalog, every marked UI
literal and the strings the sibling catalogs translate: commands, menus, tool groups and tooltips, object snaps, drafting prompts, dialogs and
Preferences; its gaps are now zero. Its plural rule is `one|other` (0 and 1 are `one`), as CLDR defines
for `pt`, and the catalog's accented letters (`Á Â Í Ó Ú à á â ã ç é ê í ó ô õ ú`) render in the
bundled fonts. The original catalog was contributed by @WladmirJunior; the remaining rows were completed
by @RicSchonfelder with AI assistance. A native-speaker terminology pass by @ffishman (2026-10-19) fixed
mistranslations (Thaw Layer, Snap type, Revolve) and made the CAD vocabulary consistent with Brazilian
usage: *snap* for every snap mode, *viewport*, *grip* and *offset* kept as loanwords (Brazilian university
AutoCAD handouts keep these names in English), *Ligar/Desligar camada*, *Explodir*, *Multilinha*.

Hungarian has **1,326 rows**: 1,320 ordinary labels, four contextual menu headings, and two
single-form count templates. It covers the reference catalog and every marked UI literal,
including Options, prompts, dialogs, and tooltips; only **Méretezés / Méret** (Dimension) differs
between the menu heading and the object label. The interface addresses the user informally, and
a count takes one form because a Hungarian numeral is followed by the singular. The translation
was written from the meaning of DraftCraft's English strings; no other product's localization was
used as a source. It has not yet been proofread by an independent native speaker.

Turkish has **1,330 rows**: the union of the existing catalogs, four contextual menu headings
(**Ölçülendirme** for the Dimension menu, **Ölçü** for the object) and two single-form count
templates, since a Turkish noun stays singular after a number ("3 commit"). No marked UI literal
falls back to English. Prompts read "… girin" for Enter and "… belirtin" for Specify, and clickable
keywords (`Top`, `Zero`, `Bottom`, `_tan to`, `nX`/`nXP`) keep the spelling the engine accepts.
The translation is original, AI-assisted work by @ogzhnklvz, written from the English strings with
Turkish desktop-CAD vocabulary (Katman, Tarama, Yuvarlatma, Pah, Öteleme, Nesne Kenetleme,
Görünüm Penceresi); the running app was reviewed by a native speaker, and line-by-line
proofreading is still to do. The bundled
egui fonts cover `Ç Ğ İ Ö Ş Ü ç ğ ı ö ş ü`.

Drawing titles, layer/layout/block/style names, parameter names and expressions, text in a
drawing, and command-line input are user data and retain their original spelling. Clickable
command keywords retain their English spelling so the text shown matches the input accepted
by the engine. CLI/MCP/control responses, engine diagnostics and command history remain
English. Uncatalogued text also falls back to English. Number formatting and the operating
system's own file-picker controls follow the existing behavior.

The bundled egui fonts cover Ukrainian (`Ґґ Єє Іі Її`), German (`ÄÖÜ äöü ß`), Czech
(`ÁČĎÉĚÍŇÓŘŠŤÚŮÝŽ áčďéěíňóřšťúůýž`, including typographic quotes `„…“`), and Hungarian
(`ÁÉÍÓÖŐÚÜŰ áéíóöőúüű`, including `„…”`).
The translations add no font assets and work on the web without system fonts.

Korean needs a font that covers **every Hangul character in its catalog** and the language
picker label. The CJK font loaded in every language (Noto Sans CJK, Microsoft YaHei, PingFang)
usually covers Hangul already, and then nothing more is loaded. Otherwise, only when Korean is
chosen, desktop builds look for a `Hang`/`Kore` face from the optional `CRAFT_FONTS_DIR` input,
then installed fonts: Malgun Gothic/Gulim on Windows, Apple SD Gothic Neo/AppleGothic on macOS,
and Nanum Gothic or Noto CJK on Linux/FreeBSD. Collection faces are checked individually, and
file reads/face scans are bounded. No system fonts or new font assets are redistributed.

Web builds cannot read installed fonts and embed no Korean face (to stay within hosting size
limits), so the web interface stays English when Korean is chosen. Without a font covering the
catalog, the saved `ko` preference is kept but the interface falls back to English; the language
command reports that a font is needed, and the picker uses the readable label **Korean** wherever
Hangul can't be shown. This change does not fix platform IME issues or localize engine output.

## Greek (`el`) interface

The Greek translation covers all **1,330** distinct source keys collected from the existing
language catalogs: **1,324** ordinary interface labels, **4** contextual menu headings and
**2** integer-count templates. The interface can be selected as **Ελληνικά** under
Edit → Interface Language, or automatically when the system language is `el-GR` or `el-CY`.
Greek integer plurals distinguish 1 from all other counts.

The terminology follows native Greek CAD vocabulary; specialist terms retain the English
name in parentheses when it helps professionals match a known CAD command (for example,
**Επίπεδο (Layer)**, **Πολυγραμμή (Polyline)** and **Διαγράμμιση (Hatch)**).
Common actions such as Open and Save appear simply in Greek. Existing command identifiers,
drawing content, names of user objects and file formats remain unchanged. The translation is
original AI-assisted work contributed by @Camthalion77 with language review; it is not sourced
from Autodesk localization files. Independent native proofreading and visual checks remain
follow-up work.

## Required languages

English is DraftCraft's source language and its default. Command names (AutoCAD's names, typed at the
command line), command IDs, keywords and icons are English in every interface language and are never
translated.

**Every new or changed interface string is translated in the same change** into the languages our
developers speak natively (the other five official languages of the United Nations, plus Italian and
Traditional Chinese), and Hebrew, a significant community throughout the world with an alphabet of its own.

| Language | Catalog | Notes |
|---|---|---|
| Arabic | `ar.tsv` | right-to-left |
| Chinese (Simplified) | `zh.tsv` | menu entries are checked by a test |
| French | `fr.tsv` | |
| Russian | `ru.tsv` | three plural forms |
| Spanish (Latin America) | `es_419.tsv` | `es_mx.tsv` (Mexico) is an overlay: it inherits `es_419.tsv` and needs a row only where Mexico's usage differs. Spain's `es.tsv` is not required and may follow later |
| Italian | `it.tsv` | |
| Chinese (Traditional) | `zh_tw.tsv` | |
| Hebrew | `he.tsv` | right-to-left; required as a significant worldwide community whose alphabet no other of our languages uses, so it has no fallback but English |

The other interface languages may be translated later, in a change of their own. Until then a missing
string shows in English; nothing breaks. `cargo xtask i18n` lists what each language still shows in
English.

Every required catalog is complete (2026-11-30): nothing in them falls back to English.


## Right-to-left languages

Arabic, Hebrew, Persian, Urdu, Pashto and Dhivehi (`rtl::is_rtl`) are laid out right to left.

**Mirrored now:**
- egui's own chrome, through `Style::right_to_left`: menus and submenus open to the left, vertical scroll
  bars sit on the left, window title bars put the close button on the left, collapsing headers and combo
  boxes mirror.
- Every dialog's contents (`rtl::body`, on each window): labels and controls line up on the right, and
  each row runs right to left, so OK/Cancel and Yes/No swap sides.
- Text in each label reads right to left, with letters joined and marks placed by the shaper.
- The ribbon (`ribbon::flip`): tabs run from the right (Home rightmost), the minimize switch follows them
  on the left; panels run from the right, with their separator and their title's arrow on the left; a
  panel's columns and buttons run from the right, and a small button puts its icon on the right, its label
  to the left of it and its drop-down arrow on the left. The layer and property lists keep their own
  insides left to right.

**Never mirrored:** the drawing and its coordinates (X grows to the right), the ViewCube and its compass,
numbers, units and dimensions, file paths, the command line's input (commands, points and options are
typed left to right as in every language), and icons whose meaning is not a direction.

**Also mirrored:**
- The menu bar: File is the rightmost title, Help the leftmost (`menus::menu_titles`).
- The application bar: the application button and Quick Access Toolbar at the right, the search box at the
  left (`ribbon::app_bar`). On a macOS integrated title bar the window buttons stay at the left and the
  mirror leaves them room.
- The file tabs, the status bar's layout tabs, readouts and toggles (`chrome.rs`, `rtl::place`).
- The docked palettes: the craft-ui docking area draws with `DockStyle::right_to_left`, so the End dock
  (Layers, Properties) is at the left and Tool Sets (Start) at the right.
- The command line's history lines (inline and in the history window) sit against the right edge; each
  line still reads in its own direction, and what you type stays left to right.
- `ui.dock` zones name the side the user sees: "left" is left on screen in a right-to-left interface too.
- Undo and Redo in the Quick Access Toolbar swap their arrows, so Undo points back (to the right). Icons
  for drawing tools (Move, Rotate, Mirror…) do not change: they describe geometry, not reading order.

## Fallback languages

A string a language has no row for is shown in the closest language its users read, and in English only
when there is none (`i18n::fallbacks`). The rules:

- **Same alphabet, hard-coded.** A language falls back only to languages written in its alphabet. A test
  (`fallbacks_stay_in_the_same_alphabet`) enforces it. The exceptions: Serbian, whose readers read both
  alphabets, and Traditional Chinese, which reads Simplified.
- **Close calls, the user's choice.** Where the nearest relative is a matter of preference (Ukrainian and
  Russian, for one), the app does not decide: Edit > Interface Language asks once, and keeps the answer.
  Until it is answered, and for automation (scripts, the control channel, MCP), the fallback is English.
  `ui.language` takes `"fallback"` to set it: `{"lang": "uk", "fallback": "ru"}` or `"en"`.
- **Plural forms** follow the language the row came from.
- Each chain is listed in full; a fallback's own fallbacks are not followed.

| Language | Falls back to, in order, then English |
|---|---|
| Spanish (Spain), Spanish (Mexico), Portuguese (Brazil), Guarani | Latin American Spanish |
| Portuguese (Portugal) | Portuguese (Brazil), Latin American Spanish |
| Galician | Portuguese (Portugal), Portuguese (Brazil), Latin American Spanish |
| Catalan | Spanish (Spain), Latin American Spanish |
| Belarusian, Kazakh, Kyrgyz, Mongolian, Tajik | Russian |
| Bulgarian | Macedonian, Russian |
| Macedonian | Bulgarian, Russian |
| Serbian (Cyrillic) | Serbian (Latin), Croatian, Bosnian, Russian |
| Serbian (Latin) | Croatian, Bosnian, Serbian (Cyrillic) |
| Croatian | Bosnian, Serbian (Latin) |
| Bosnian | Croatian, Serbian (Latin) |
| Czech / Slovak | each other |
| Chinese (Traditional) | Chinese (Simplified) |
| Pashto | Persian |
| Marathi, Nepali | Hindi |
| Afrikaans | Dutch |
| Danish | Norwegian, Swedish |
| Norwegian | Danish, Swedish |
| Swedish | Norwegian, Danish |
| Azerbaijani | Turkish |
| Malay / Indonesian | each other |
| Estonian | Finnish |

**Close calls** (the user chooses the related language or English): Ukrainian (Russian), Romanian
(Italian), Albanian (Italian), Uzbek (Turkish), Somali (Arabic; Somali is written in the Latin alphabet,
so this one shows Arabic script and needs an Arabic font).

**English, by the alphabet rule:** Polish, Slovenian, Georgian, Armenian, Latvian, Lithuanian, Persian,
Urdu, Dhivehi, Lao, and every language with no close relative among the catalogs.

## Adding translations

Interface strings are translated at display time from catalogs compiled into the app.

- `crates/ui-egui/src/i18n/*.tsv` are UTF-8 with three tab-separated columns:
  `context`, `English source`, and `translation`. Ordinary labels have an empty context.
  Optional `menu` entries translate menu headings via `i18n::menu` / `i18n::tr_menu`;
  without one, the ordinary translation is used.
- `@plural` entries hold the language's forms for integer counts: Ukrainian `one|few|many`,
  German and Spanish `one|other`, Brazilian Portuguese `one|other` (0 and 1 are `one`),
  Czech `one|few|other` (1; 2–4; everything else, including 0, 11, 21 and 22).
  Korean and Hungarian have one form (`other`) for all integer counts.
  The API takes `u64`, so fractional counts are not accepted.
- Register a new catalog in `i18n::LANGUAGES`, add its preference variant and code/name,
  and set its integer plural rule and form count on the `Language` row.
- Use `crate::tl!("English label")` for a literal, `i18n::t(label)` for a known dynamic UI
  label, and `crate::tf!("Version {version}", version = value)` for named placeholders.
  Translate only at the display boundary; never look up arbitrary user names or identifiers.
- Windows retain explicit IDs based on their English source, and tool groups retain their
  source names as keys, so switching languages preserves their state.
- Add a translation attribution row in `ATTRIBUTION.md`, update the language lists, and add
  the language's locale tags and plural rule. The rendering, font-glyph and live-switch tests
  run for every catalog; no test checks one language's wording, and adding a command needs
  only its English label.
- Catalogs are embedded and parsed once. Missing or malformed rows cannot crash the app;
  tests reject invalid rows, duplicate keys, changed placeholders, and mismatched ellipses.
- `cargo test -p draftcraft-ui-egui i18n` checks the catalogs, locale resolution, preferences,
  integer plurals, bundled glyphs and actual egui renders with language switching.
  `cargo xtask i18n` prints the strings each language shows in English. `cargo xtask assets` checks asset attribution;
  `cargo xtask ci` runs the workspace quality gates.

Translations are original work under `MIT OR Apache-2.0`, written from the meaning of
DraftCraft's English strings. Do not copy proprietary localization resources.
