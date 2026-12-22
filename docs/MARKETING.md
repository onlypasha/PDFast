# PDFast Marketing Playbook

Copy kit and zero-budget distribution plan for PDFast (`https://github.com/onlypasha/PDFast`). All claims below come from the repository's documentation, `SECURITY.md`, `docs/PERFORMANCE_030.md`, `docs/WINDOWS_INSTALLER.md`, and `main` commit `dca79cc`.

---

## 1. GitHub Repo Copy Kit

### About Description (GitHub Sidebar)

Target: 350 characters or fewer.

> Offline Windows x64 PDF reader in Rust with up to 8 tabs, AppContainer worker isolation, and Minisign-verified portable releases. Benchmarked at 43.12 MB text / 59.50 MB scan peak private memory (8 tabs, v0.3.0). On main: streaming 1-bit CCITT decode passes 109/109 public PDFs, including the 22 MP 1930 IRS Form 1040. Apache 2.0.

*(Length: 330 characters)*

### Recommended GitHub Topics (10)

`rust`, `pdf-reader`, `pdf-viewer`, `windows`, `offline-first`, `appcontainer`, `minisign`, `egui`, `hayro`, `open-source`

### GitHub Social Preview Copy

- **Headline:** Read up to eight PDFs offline in one window
- **Subhead:** Rust desktop reader for Windows x64 with AppContainer PDF isolation and Minisign-verified portable releases.
- **Footer badge (optional):** Apache 2.0 · 43.12 MB text / 59.50 MB scan (v0.3.0, 8 tabs)

---

## 2. Organic Distribution Drafts

### Show HN

**Headline alternatives**

- Option A: `Show HN: PDFast, an offline Windows PDF reader in Rust with AppContainer isolation`
  - Rationale: Names the platform, language, and primary security differentiator in one scannable line.
- Option B: `Show HN: PDFast – 43 MB peak private RAM for 8 PDF tabs (Rust + AppContainer)`
  - Rationale: Leads with a concrete, falsifiable memory figure from `docs/PERFORMANCE_030.md` that invites technical inspection.
- Option C: `Show HN: PDFast, a portable PDF reader verified with Minisign and isolated per document`
  - Rationale: Appeals to security-minded HN readers who care about supply-chain checks and sandboxing.

**Body copy**

> I built PDFast, an offline PDF reader for Windows x64 written in Rust (egui, wgpu, Hayro, vello_cpu). It opens up to eight tabs in one window and keeps each tab's reading position, zoom, rotation, and color filter separate.
>
> Security boundary: on Windows, each loaded PDF is parsed and rendered in a separate worker process running inside an AppContainer with no extra capabilities, attached to a Job Object that limits memory and process count. The main UI process keeps your normal user permissions to open files, handle IPC replies, and run printing and updates. Unix support is experimental; `main` disables core dumps on Unix workers and sets `PR_SET_DUMPABLE=0` and `no_new_privs` on Linux, though Unix workers still run with your user account permissions.
>
> Measured v0.3.0 numbers on Windows x64 (Intel Iris Xe, DX12, Remote Display 32 Hz): opening eight tabs of synthetic documents peaked at 43.12 MB combined private memory for text and 59.50 MB for scans. Remote Display tests did not establish a steady 60 FPS. In that release, 108 of 109 public PDFs (RFC Editor + IRS prior-year forms) rendered every sampled page; the 1930 IRS Form 1040 (3,592 × 6,130 px) hit the 16 MP image limit.
>
> Recent changes on `main` (not yet released as a new binary) add a streaming 1-bit CCITT decoder up to 48 MP that cancels past the requested tile, bringing local public corpus rendering to 109/109. `main` also adds streaming print (`Request::PrintPage`), DX12 shared dynamic uniform buffers with bucketed texture reuse, and lower Windows font duplication. We have not re-run RAM or FPS benchmarks on `main` yet.
>
> Distribution notes: the v0.3.2 portable EXE is paired with a Minisign-signed manifest for verification before running. There is also an optional Inno Setup installer, and it is explicitly unsigned (no Authenticode signature and outside the Minisign manifest).
>
> Repo: https://github.com/onlypasha/PDFast
> License: Apache 2.0

---

### Reddit

#### `r/rust`

**Headline alternatives**

- Option A: `PDFast: offline Windows PDF reader in Rust with AppContainer workers and streaming CCITT`
- Option B: `Rendering a 22 MP 1930 IRS scan inside an AppContainer-isolated Rust PDF reader`
- Option C: `Lessons from building a multi-tab PDF reader in Rust (egui, Hayro, DX12, AppContainer)`

**Body copy**

> Sharing PDFast, an Apache 2.0 Windows x64 PDF reader written in Rust (`pdf-app` with egui/eframe/wgpu, `pdf-core` with Hayro/vello_cpu, and `pdf-windows` for Win32 printing and Job Object / AppContainer sandboxing).
>
> On Windows, parsing and rasterizing happen in a separate `--pdfast-worker` process launched inside an AppContainer with an empty capability list. The parent opens the file, checks metadata, and streams PDF bytes over a pipe. Switching away from a regular tab tears down its worker process and caches to keep memory down.
>
> In our v0.3.0 local benchmark (8 tabs of synthetic PDFs, Windows x64, Intel Iris Xe, DX12, Remote Display 32 Hz), combined private memory peaked at 43.12 MB for text and 59.50 MB for scans. Remote Display tests did not prove a steady 60 FPS. Out of 109 public PDFs (80 RFCs + 29 IRS prior-year forms), 108 rendered every sampled page, while the 1930 IRS Form 1040 (3,592 × 6,130 px) exceeded the 16 MP limit.
>
> On `main` since v0.3.2, we added a streaming 1-bit CCITTFaxDecode path up to 48 MP that never allocates a full `src_w × src_h` buffer and cancels decoding after the last row needed for the visible tile. Local corpus tests now pass 109/109. We also added `Request::PrintPage` streaming for printing, a shared dynamic uniform buffer plus bucketed texture reuse for DX12, and reduced Windows font duplication. Memory and frame-rate benchmarks have not been re-measured on `main` yet.
>
> Source and reproducible benchmark scripts: https://github.com/onlypasha/PDFast
> Feedback on the renderer, GPU cache, or Linux/macOS sandboxing plan is welcome.

#### `r/windows`

**Headline alternatives**

- Option A: `PDFast v0.3.2: portable offline PDF reader for Windows x64 (43 MB RAM for 8 text tabs in v0.3.0 tests)`
- Option B: `I built an offline, portable Windows PDF reader that keeps each document in its own AppContainer`
- Option C: `Looking for a lightweight Windows PDF reader? Here is PDFast (Apache 2.0, portable, no telemetry)`

**Body copy**

> If you want a small offline PDF reader on Windows x64 that stays out of your default file associations, I built PDFast (Apache 2.0).
>
> What it does:
> - Opens up to eight PDFs in one window, each keeping its own scroll position, zoom, rotation, and color filter (Original, Sepia, Dark).
> - Prints in original document colors on Windows and keeps on-screen filters out of printouts.
> - Searches phrases across two lines on the same page (`Ctrl+F`) and keeps your last 10 recent files in `%LOCALAPPDATA%\PDFast\history.tsv` (passwords are never saved).
> - Runs each PDF parser/renderer inside a separate Windows AppContainer process with no extra capabilities.
>
> One honest note on downloads: the recommended download is the portable v0.3.2 EXE, which comes with a Minisign manifest and signature so you can verify it before running. There is also an optional Setup EXE for a Start Menu shortcut and Settings → Apps entry, but it currently has no Authenticode signature and is not covered by the Minisign manifest.
>
> In local v0.3.0 testing (8 tabs), synthetic text PDFs peaked at 43.12 MB private memory and scans peaked at 59.50 MB. Remote Display tests did not establish a steady 60 FPS, and newer optimizations on `main` have not been re-benchmarked yet.
>
> Download and docs: https://github.com/onlypasha/PDFast

#### `r/privacy`

**Headline alternatives**

- Option A: `PDFast: offline Windows PDF reader with AppContainer isolation and Minisign-verified portable builds`
- Option B: `An open-source PDF reader that verifies updates with Minisign and never phones home with telemetry`
- Option C: `Honest security boundaries for PDFast, an offline Rust PDF reader`

**Body copy**

> PDFast is an Apache 2.0 offline PDF reader for Windows x64 built in Rust. It processes files locally, sends no application telemetry, and never writes PDF passwords to disk.
>
> How isolation works (and where it stops):
> - On Windows, each loaded PDF runs in a separate worker process inside an AppContainer with no additional capabilities, bound to a Job Object that limits memory and child processes.
> - The main UI process still holds your user account permissions. Do not treat it as a replacement for a VM when opening suspicious attachments on a machine with sensitive data.
> - Builds with an embedded public key check GitHub for updates at startup and every 24 hours without sending file paths, history, or PDF contents. Updates require a valid Minisign Ed25519 signature over the manifest and a matching SHA-256. Set `PDFAST_NO_UPDATE_CHECK=1` to disable automatic checks.
> - On Linux/macOS (experimental), `main` disables core dumps and enables Linux `PR_SET_DUMPABLE=0` and `no_new_privs`, yet Unix workers still run with your user account permissions.
> - Recommended download is the portable v0.3.2 EXE with its Minisign signature. The optional Windows Setup EXE is unsigned and excluded from the Minisign manifest.
>
> Security model and test scope: https://github.com/onlypasha/PDFast/blob/main/SECURITY.md

---

### Product Hunt

**Tagline** *(under 60 characters)*

- Option A: `Offline Windows PDF reader in Rust, isolated per document` *(57 chars)*
- Option B: `Read 8 PDFs offline with AppContainer worker isolation` *(54 chars)*
- Option C: `Portable Windows PDF reader verified with Minisign` *(50 chars)*

**Short Description** *(under 260 characters)*

> Open up to eight PDFs offline in one window on Windows x64. Each document renders inside an AppContainer worker with no extra capabilities. Portable v0.3.2 builds include Minisign signatures and zero application telemetry. Apache 2.0.

*(Length: 234 characters)*

**Maker Comment**

> Hi Product Hunt, I built PDFast because I wanted a fast, offline Windows PDF reader that keeps several documents open in one window and treats untrusted PDFs seriously.
>
> Every PDF you load on Windows is parsed and rendered in a separate process inside an AppContainer sandbox with no extra capabilities. Reading positions, zoom, rotation, and Sepia/Dark filters stay per tab, and printouts always use the document's original colors.
>
> Two things I want to be upfront about:
> 1. Benchmarks in the repo are from v0.3.0 (43.12 MB peak private memory for 8 synthetic text tabs and 59.50 MB for scans, measured on a 32 Hz Remote Display session that did not prove a steady 60 FPS). Newer `main` commits add streaming 1-bit CCITT decode (now passing 109/109 public PDFs locally, including the 22 MP 1930 IRS Form 1040), streaming print, and DX12 upload changes, and have not been re-measured yet.
> 2. The recommended v0.3.2 portable EXE is verifiable with Minisign before you run it. The optional Setup EXE is unsigned and outside the Minisign manifest.
>
> Everything is open source under Apache 2.0 at https://github.com/onlypasha/PDFast. I am here to answer questions about the sandbox, renderer, or roadmap.

---

## 3. Top 5 Growth Ideas (from the 139-Idea Library)

Selected for a $0 budget, solo/small developer-led open-source Rust desktop project.

### 1. Open Source as Marketing (#123)
- **Why it fits:** PDFast already solves hard, reusable PDF and Windows problems (`pdf-core`'s streaming 1-bit CCITT decoder and `pdf-windows`'s AppContainer test harness). Publishing focused technical notes or standalone utilities earns trust from Rust and security developers who rarely click product ads.
- **How to start:**
  1. Write a short technical note in `docs/` explaining how `ccitt.rs` decodes 1-bit scans row by row up to 48 MP and cancels early per tile.
  2. Link directly to the AppContainer loopback verification test (`cargo test -p pdf-windows --locked sandbox -- --nocapture`) in relevant security threads.
  3. Label beginner-friendly issues (like Unix sandboxing acceptance criteria already documented in `SECURITY.md`) with `good first issue` and `help wanted`.
- **Expected outcome:** Steady organic GitHub stars, external code reviews, and contributors focused on Unix sandboxing and rendering edge cases.
- **Resources needed:** 2–3 hours of technical writing per month, $0 budget, Rust and Win32 knowledge.

### 2. Proprietary Data Content (#6)
- **Why it fits:** Most lightweight PDF viewers make vague speed claims. PDFast already tracks a reproducible 109-file public corpus (`docs/profiling/corpus-030.csv`), exact synthetic 8-tab memory numbers, and an honest Remote Display DwmFlush probe.
- **How to start:**
  1. Re-run `docs/PERFORMANCE_030.md` commands on a local 60 Hz display once the next release after `dca79cc` is cut, publishing before/after CSVs.
  2. Publish a concise write-up comparing v0.3.0 (108/109) against the new release (109/109) and explaining the 1930 IRS Form 1040 22 MP failure and fix.
  3. Post the write-up and reproducible PowerShell commands to Rust and systems-programming communities.
- **Expected outcome:** High-signal backlinks, credible citations in "lightweight PDF reader" discussions, and clear proof for every README claim.
- **Resources needed:** 1 afternoon on a local Windows 60 Hz machine, $0 budget, existing `tools/` scripts.

### 3. Reddit Marketing (#38)
- **Why it fits:** PDFast's core audience gathers in `r/rust`, `r/windows`, and `r/privacy`. All three communities reward transparent engineering trade-offs and downvote polished sales copy.
- **How to start:**
  1. Use the tailored drafts in Section 2 above, leading with one angle per subreddit (architecture for `r/rust`, portability and UX for `r/windows`, threat model and Minisign verification for `r/privacy`).
  2. Wait 48 hours between posts and reply directly to skepticism around the unsigned installer, Remote Display FPS limits, and Unix worker permissions.
  3. Fold recurring questions into `README.md` or `SECURITY.md` after each thread.
- **Expected outcome:** First wave of real-world desktop testers reporting edge-case PDFs, printer driver quirks, and 60 Hz frame timings.
- **Resources needed:** 1–2 hours per release cycle, $0 budget, active maintainer replies.

### 4. Changelogs (#108)
- **Why it fits:** PDFast ships verifiable releases with SHA-256 hashes, Minisign manifests, and candid limitations. Treating every release note as a readable engineering changelog gives early users a reason to return and share updates.
- **How to start:**
  1. Standardize every GitHub Release into three short sections: user-visible changes, verified test delta (corpus and memory when re-measured), and known limits/unsigned-asset notice.
  2. Include the exact verification snippet version variable (`$v = 'X.Y.Z'`) right next to the download links.
  3. Cross-link the new release notes from `README.md` and `docs/PERFORMANCE_*.md`.
- **Expected outcome:** Higher upgrade completion, stronger trust among security-conscious users, and shareable release URLs for HN and RSS readers.
- **Resources needed:** 30–45 minutes per release, $0 budget.

### 5. Product Hunt Alternatives (#82)
- **Why it fits:** People searching for "offline PDF reader Windows" or "Adobe Reader alternative" frequently check directories like AlternativeTo alongside GitHub. Listing PDFast there captures high-intent searchers permanently at $0 cost.
- **How to start:**
  1. Create an AlternativeTo listing tagged Windows, Open Source, Apache 2.0, Portable, and Offline, reusing the verified copy from Section 1.
  2. Submit PDFast to curated Awesome Rust / open-source Windows lists that match the repo's licensing and stability criteria.
  3. Keep the listing updated with one screenshot of the multi-tab window and a clear note distinguishing the signed portable EXE from the unsigned Setup EXE.
- **Expected outcome:** Ongoing referral traffic from users actively replacing bloated or cloud-tied PDF viewers.
- **Resources needed:** 1–2 hours one-time setup, 15 minutes per major release, $0 budget.
