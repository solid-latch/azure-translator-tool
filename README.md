# Azure Translator Tool

**English** | [日本語](README.ja.md)

A lightweight native 64-bit Windows (`Windows 10 / 11`) desktop utility built in pure Rust (`egui` / `eframe`) that combines **Azure Translator Text API v3.0** (132-language translation and English bilingual dictionary lookup) with **local CPU ONNX screen and clipboard OCR** (`ocrs`, `PaddleOCR`, `manga-ocr`). Distributed as a single portable `.exe` with system tray residency—requiring no Electron, Python, or external `onnxruntime.dll`.

<p align="center">
  <img src="docs/images/Wide_History-On.png" width="820" alt="Azure Translator Tool — Left/Right Split Workspace with Session Translation History"><br>
  <sub>Left / Right split workspace with sentence-aligned translation cards, chronological session history, and monthly F0 quota counter</sub>
</p>

---

## Disclaimer (Unofficial Project, BYOK & Azure Billing Responsibility)

- **Independent & Unofficial**: This software is an independent personal open-source project and is **not** affiliated with, endorsed by, or sponsored by Microsoft Corporation.
- **BYOK (Bring Your Own Key) & Official Documentation**: Cloud translation and bilingual dictionary features require a Microsoft Azure Translator API key and region provisioned and managed by you under your own Azure subscription (**`OCR Only` mode** operates completely offline and requires no Azure account or API key). Refer directly to Microsoft's official documentation and pricing pages for current service terms, quotas, and rates:
  - Azure AI Translator documentation: https://learn.microsoft.com/azure/ai-services/translator/
  - Azure AI Translator pricing: https://azure.microsoft.com/pricing/details/cognitive-services/translator/
- **Billing Responsibility**: Azure account registration, identity or credit-card verification, pricing tier selection (for example, `F0` vs. pay-as-you-go `S1`), Azure Cost Management budgets and alerts, API key custody, and **all charges billed by Microsoft are solely the user's responsibility**.
- **Local 2,000,000-Character Counter Limitations**: The built-in monthly 2,000,000-character usage indicator and optional local hard-guard (`usage.json`) are **client-side local estimates only and do NOT guarantee prevention of Azure charges**:
  1. **Local folder scope only**: Tracks only HTTP `200 OK` billable requests recorded in the current portable folder's `usage.json`. It does not query Azure Portal billing APIs and cannot observe usage from other PCs, other portable copies, or external applications sharing the same key.
  2. **UTC calendar-month reset**: Automatically resets at `00:00 UTC` on the 1st of each calendar month (`YYYY-MM`), which may differ from your Azure subscription's billing cycle.
  3. **Character-counting difference**: Counts normalized Unicode scalar values (`char`) locally, which can differ slightly from Azure's server-side UTF-16 code-unit calculation.
  4. **Tier-independent client counter**: If a paid pricing tier (such as `S1`) is provisioned on your Azure resource, Microsoft bills per character from the first request regardless of this local 2,000,000-character counter.
- **No Warranty / No Liability**: This software is provided `"AS IS"` without warranty of any kind under the [MIT License](LICENSE). The author and copyright holder assume zero liability for any API usage fees, billing disputes, or damages arising from the use of this software.

---

## Key Features

### Lightweight Native Executable & System Tray Residency
- Single native Windows GUI binary with single-instance wake behavior and procedural multi-size icon rendering.
- Closes to the system tray by default (`close_to_tray: true`), with quick tray controls for immediate/delayed screen OCR, active OCR model switching, Always-on-Top toggling, and Settings access.
- Orientation-adaptive split workspace (`Left / Right` or `Top / Bottom`) with independent saved window dimensions and draggable splitter ratios.
- Optional Win32 global hotkeys (`RegisterHotKey` with `MOD_NOREPEAT`) for toggling the main window and launching screen OCR—**unassigned and disabled by default on first launch** to avoid shortcut conflicts with other applications.

### 100% Local CPU ONNX Screen & Clipboard OCR (`OCR Only` Offline Mode)
- **Multi-monitor region capture**: Drag-select across the full Windows virtual screen (`SM_XVIRTUALSCREEN..SM_CYVIRTUALSCREEN`), automatically hiding the application window during capture.
- **Delayed capture with tray countdown**: Configurable `1–30` second delay (default `5` s) via the system tray menu or right-clicking the input-bar OCR button, rendering a live per-second numeric countdown badge on the tray icon (`Esc` or tray menu cancels).
- **`Ctrl+V` clipboard image OCR**: Pastes and recognizes clipboard images (`PNG`, `image/png`, `CF_DIBV5`, `CF_DIB`) automatically whenever `CF_UNICODETEXT` is absent, keeping standard text paste untouched.
- **Pure-Rust CPU inference**: Runs locally via `ocrs` and `rten` on a dedicated worker thread with single-resident session management (dropping any prior model before loading a new one so at most one ONNX model resides in RAM). **Captured images never leave your PC.**
- **`OCR Only` offline mode**: Toggling **`OCR Only`** in the input bar blocks all Azure network requests and turns the app into a standalone offline screen/clipboard text extractor (with optional post-OCR auto-copy to clipboard).

### 6 Built-in On-Demand OCR Models
No model weights are bundled in the executable; download only the profiles you need in `Settings -> OCR`:

| Model ID | Engine | Target Scripts / Languages | Approx. Size |
| --- | --- | --- | ---: |
| `en-ocrs` *(default)* | `ocrs` | English & Latin scripts (resilient to complex backgrounds and game UIs) | ~12.2 MB |
| `ppocr-v6-tiny` | `paddle_ctc` | 49 languages — English, European & Chinese *(excludes Japanese)* | ~6.3 MB |
| `ppocr-v6-small` | `paddle_ctc` | 50 languages — Japanese, English, European & Chinese | ~31.3 MB |
| `ppocr-v5-korean` | `paddle_ctc` | Korean (Hangul) + English & alphanumeric | ~18.3 MB |
| `ppocr-v5-eslav` | `paddle_ctc` | Russian, Ukrainian & Belarusian (Cyrillic) + English & alphanumeric | ~12.7 MB |
| `manga-ocr-2025` | `manga_ocr` | Japanese vertical text, furigana skipping, manga speech bubbles & stylized fonts *(commit & SHA-256 pinned)* | ~140.4 MB |

### 132-Language Translation & Smart Bilingual Dictionary Routing
- Supports **132** Azure Translator languages plus automatic source detection (`auto`), customizable priority language lists, configurable auto-swap partner language, and language-pair lock.
- Three query routing modes:
  - **`Auto`**: Eligible short words and 1–3-word phrases involving English (`en`) query `/dictionary/lookup` first (grouped by part of speech with back-translations and expandable `/dictionary/examples`) and automatically fall back to `/translate` when no dictionary entry matches. Sentences route directly to `/translate` with sentence-length alignment (`includeSentenceLength=true`). Local Japanese Kana detection skips redundant `/detect` requests.
  - **`Sentence Translation Only`**: Always executes sentence-aligned translation via `/translate`.
  - **`Dictionary Lookup Only`**: Queries `/dictionary/lookup` exclusively for language pairs that include English (`en`).
- Optional in-memory chronological session history (`HistoryLog`) supporting source-hiding reading mode, drag-and-drop row reordering, in-place re-querying, and single-click delete undo.

| Top / Bottom Compact & Dictionary Mode | Session History List Edit Mode |
| :---: | :---: |
| <img src="docs/images/Compact_Dictionary-On.png" width="250" alt="Top/Bottom Compact Split & Bilingual Dictionary Lookup Mode"> | <img src="docs/images/Wide_History-On_Edit-On.png" width="477" alt="Session History List Edit Mode with Drag-and-Drop Row Reordering"> |
| Compact vertical split with POS-grouped dictionary lookup, back-translations, and expandable examples | List Edit Mode with drag-and-drop row reordering, in-place re-query, and row deletion |

### 9 UI Locales & Native Windows Font Fallback
- Built-in UI localization across 9 languages:
  - `日本語` (`ja`), `English` (`en`), `简体中文` (`zh-Hans`), `한국어` (`ko`), `Русский` (`ru`), `Deutsch` (`de`), `Español` (`es`), `Português (Brasil)` (`pt`), and `Français` (`fr`).
- Detects the active Windows preferred UI display language on first launch (`GetUserPreferredUILanguages` / `GetUserDefaultLocaleName`) and configures script-aware native Windows system font fallback (`Segoe UI`, `Yu Gothic` / `Meiryo` / `BIZ UDGothic` / `MS Gothic`, `Microsoft YaHei`, `Malgun Gothic`).

---

## Download & Installation

1. **Download from GitHub Releases**: Visit [GitHub Releases](https://github.com/solid-latch/azure-translator-tool/releases) and download the latest `azure-translator-tool.exe` (or extract `azure-translator-tool.exe` if distributed inside a `.zip` release archive).
2. **Place in a Dedicated Writable Folder**: No installer, Python runtime, or external `onnxruntime.dll` is needed. Create a dedicated user-writable folder (for example, `azure-translator-tool/` under a personal apps or documents directory), place `azure-translator-tool.exe` inside it, and launch it directly. Because `config.json`, `usage.json`, and `models/` are created alongside the executable, avoid admin-protected system folders (such as `Program Files`) as well as running the binary loose inside a shared `Downloads` folder.
3. **SmartScreen & Source Build Option**: Unsigned release binaries may trigger a standard first-launch Windows SmartScreen prompt (detailed below under [Windows SmartScreen Notice](#windows-smartscreen-notice)). Users who prefer compiling locally can follow [Building from Source](#building-from-source) at the bottom of this page.

---

## System Requirements, Portable Layout & Uninstallation

### Supported OS
- **64-bit Windows 10 / Windows 11** (`x86_64-pc-windows-msvc`).

### Portable Directory Layout
Place `azure-translator-tool.exe` in any user-writable folder. All runtime files are stored next to the executable:

```text
<app-folder>/
├── azure-translator-tool.exe
├── config.json                       # UI preferences, hotkeys, language settings, Azure endpoint/region (NO API key)
├── usage.json                        # Local UTC monthly character counter
└── models/
    ├── models_manifest_cache.json    # Optional cached external catalog (created only if a custom HTTPS catalog URL is fetched)
    └── <model_id>/                   # Installed on-demand OCR model directory (.onnx, dictionary/vocab, model_config.json)
```

- Session translation and OCR history (`HistoryLog`) is kept **strictly in RAM** for the active process lifetime and is never written to disk.

### Windows SmartScreen Notice
Because portable release binaries are not signed with a commercial Authenticode EV code-signing certificate, Windows Defender SmartScreen may display a standard unrecognized-app prompt on first launch (`Windows protected your PC` -> `More info` -> `Run anyway`). Alternatively, you can inspect the source code and build the executable locally using the instructions below.

### Clean Uninstallation
1. If you saved an Azure API key, open `Settings -> API & Quota` and click **Delete Saved Key** (or open Windows Credential Manager -> *Windows Credentials* and remove `azure-translator-tool/azure_api_key`).
2. Right-click the system tray icon and click **Exit**.
3. Delete `<app-folder>/`. No registry keys or AppData files are created by the application.

---

## Quick Usage Guide

### Offline Screen & Clipboard OCR (`OCR Only`)
1. Launch `azure-translator-tool.exe` and open `Settings -> OCR`.
2. Download one or more OCR models (for example, `en-ocrs`, `ppocr-v6-small`, or `manga-ocr-2025`).
3. Enable the **`OCR Only`** pill toggle in the input bar.
4. Capture text using the input-bar OCR viewfinder button, right-click / tray delayed capture, an assigned global OCR hotkey, or `Ctrl+V` when an image is on the clipboard.

### Cloud Translation & Bilingual Dictionary (BYOK)
1. Open `Settings -> API & Quota`.
2. Enter your Azure Translator endpoint (defaults to `https://api.cognitive.microsofttranslator.com`), region (required for regional Translator resources), and API key, then click **Save Key**.
3. Optionally click **Test Connection** (sends a zero-billable-character `/detect` probe).
4. Ensure **`OCR Only`** is turned off, enter or OCR-capture text, and run translation/dictionary lookup via the execute button or `Enter` (`Ctrl+Enter` when `Enter to submit` is disabled).
5. To align the local character counter with metrics shown in Azure Portal, use **Portal Override** or **Reset** under `Settings -> API & Quota`.

---

## Privacy & Security

- **Windows Credential Manager Key Isolation**: Your Azure API key is stored exclusively in the OS-encrypted Windows Credential Manager (`CRED_TYPE_GENERIC`, target `azure-translator-tool/azure_api_key`, persistence `CRED_PERSIST_LOCAL_MACHINE`). It is never serialized to `config.json`, is masked in password inputs by default, and is scrubbed (`[REDACTED]`) from HTTP, transport, and JSON parse error messages.
- **Strict Local Image Boundary**: Screen snips and clipboard images are decoded and recognized strictly in local memory on your CPU. Only plain text is sent to your configured Azure Translator endpoint when executing translation, detection, or dictionary requests.
- **Minimal Network Scope & Zero Telemetry**: The application includes zero telemetry, analytics, crash reporting, or automatic background update checks. Outbound HTTPS connections occur exclusively to:
  1. Your configured Azure Translator v3.0 endpoint (`https://api.cognitive.microsofttranslator.com` by default) when you initiate a translation, language detection, dictionary lookup/example query, or connection test.
  2. Built-in OCR model hosts (`https://ocrs-models.s3-accelerate.amazonaws.com/` and `https://huggingface.co/` repositories under `PaddlePaddle/*` and `l0wgear/manga-ocr-2025-onnx`) **only** when you explicitly start a model download in `Settings -> OCR` (plus any custom `https://` catalog URL you manually configure and fetch).

---

## Building from Source

### Prerequisites
- **OS**: 64-bit Windows 10 or Windows 11
- **Rust Toolchain**: `x86_64-pc-windows-msvc`, Rust **1.94** or newer (Edition 2024; MSRV `1.94` required by `rten 0.28`)
- **C++ Build Tools**: Visual Studio Build Tools with the MSVC C++ linker
- **Windows SDK**: Windows 10 / 11 SDK providing `rc.exe` (invoked by `build.rs` to compile the procedurally generated multi-size application icon resource)

### Build & Test Commands

```powershell
git clone https://github.com/solid-latch/azure-translator-tool.git
cd azure-translator-tool

# Build optimized native Windows GUI executable
cargo build --release

# Run unit and headless UI layout tests
cargo test
```

The compiled portable binary will be located at `target\release\azure-translator-tool.exe`.

---

## License & Third-Party Notices

- **Application Source Code**: Licensed under the [MIT License](LICENSE) (`Copyright (c) 2026 solid-latch`).
- **On-Demand Third-Party OCR Models**: OCR model weights, vocabularies, and character dictionaries downloaded on demand by the user (`ocrs`, `PaddlePaddle` PP-OCRv5 / PP-OCRv6, and `l0wgear/manga-ocr-2025-onnx` derived from `kha-white/manga-ocr`) are external third-party artifacts not distributed in this repository and are governed by their respective upstream licenses and terms.
