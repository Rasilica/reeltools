# Reeltools offline workbench

## 1. Identity
The reference is the local Seamcut editor. A person can use the same eight operations on a file or the built-in test signal. There is no sign-in, upload, playback or local server.

## 2. Colour
Use the editor's light palette and token names. The table is #f2f4f4, paper #fff, ink #172123, soft text #445256, line #cbd3d5, raised controls #e2e7e8, action #006a59, hover #005245 and edit marks #c8102e. A translucent edit mark locates a removable interval on the waveform. Use neutral grey behind colour previews.

## 3. Type
Avenir Next, Segoe UI Variable, Apple SD Gothic Neo, Malgun Gothic and system sans. Body 16 px, form and table labels 14 px, headings 22 and 32 px. Use tabular digits for sample times and prevent Korean word breaks.

## 4. Layout
The document scrolls. A centered header spans the tool rail and a single workspace. Read the active action, source and parameters, then the actual result. Below 760 px the rail becomes a grouped native selector above the workspace. Avoid horizontal scrolling, including at 320 px. No sticky controls.

## 5. Components and flow
Buttons and links use at least 44 px targets, 6 px radius and a 3 px focus ring. The source file action is prominent at rest. A changed file or setting makes Run the primary action. The output includes a real waveform or frame preview and a download action.

| State | What is shown | Action and exit | Side effects |
|---|---|---|---|
| Starting | Preparing the local engine | Ready or error | Compile embedded bytes only |
| Ready | Example input and computed data | Choose a local file or change tools | No download until clicked |
| Edited | Source name, parameters and run action | Process or return to the example | Clear old result and URL |
| Missing backing | Original and background picker | Pick matching PCM | No mixing until selected |
| Running | Progress and cancel | Finish or cancel | Lock inputs. One job reads blocks in order |
| Failed or cancelled | Reason beside preserved inputs | Fix settings or retry | Discard partial output |
| Ready to save | Numeric result, output format and save link | Save or edit | No automatic downloads |
| Large binary output | Destination chooser when supported | Save, decline, or use the CLI | Write chunks to a new destination |

## 6. Interaction
No entrance animations. Use hover, pressed, selected, busy and keyboard focus states. A visible native progress element reports work. Escape cancels the active calculation. Inputs are read only after selection.

## 7. Accessibility
Use native controls, named fields, a status region, table headers and a text summary alongside the visual. Buttons stay reachable by keyboard and preserve their labels at small widths.

## 8. Delivery
The Rust packager embeds the same tested module and WASM in a single HTML file. The browser can run it offline. The library, CLI and module remain separate entry points.

## 9. Acceptance
Verify the actual downloaded numbers and bytes. Exercise all tools, replacement of inputs, rejection and retry, cancellation, and offline startup. Inspect desktop and narrow layouts and check for overflow, clipped controls and stale outputs.
