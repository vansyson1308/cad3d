# Reviewer guide: Hardware AI Studio, smart lamp exercise

**Draft. Not submitted to anyone.** This guide lets a reviewer check the plugin on one Windows PC. No hardware, no developer tools and no account
other than the one for the AI app are needed. The CAD page is in Vietnamese; the words you need are translated below.

## What the plugin does

It connects an AI app to two programs that run on the same PC:

- **CAD** (25 tools named `cad_…`): works out the shape of a small desk lamp, checks whether its parts fit, and draws it.
- **Circuit lab** (13 tools named `lab_…`): runs real firmware in a simulator and reports what the lamp output did.

The plugin is a bridge. The programs come with a separate installer, and without it the plugin says that nothing is installed.

## Before you start

1. Use a test account or a virtual machine with Windows 10 or 11, x64. This also makes clean-up trivial.
2. Install the app, then the plugin. **The installer in this round is unsigned**, so Windows may warn you. Do not turn off any protection for it. If your policy does not allow
   unsigned programs, stop here and tell us: that is a finding.
3. Open Hardware AI Studio and keep its page open beside the AI app.

## The exercise

Paste each prompt in a new conversation, in order.

### 1. The lamp and its memory

> Use Hardware AI Studio. Create a smart lamp project named "Review trial 1". Use thresholds 40 and 60, with the lamp off at the start. Run the light series 80, 51, 20, 51, 80 and show me the lamp at sample 2 and at sample 4.

| Check | Expected |
|---|---|
| Lamp output | `0, 0, 1, 1, 0` |
| Sample 2 | light level 51, lamp **off** |
| Sample 4 | light level 51, lamp **on** |

The same light level gives two results. That is correct: between 40 and 60 the lamp keeps its last state. The state is written on the picture as `OFF` or `ON`, so you do not need to tell colours apart.
On the CAD page the words are `đèn TẮT` (lamp off) and `đèn BẬT` (lamp on).

### 2. A second series

> Run the series 80, 40, 39, 40, 59, 60, 59 with the same thresholds.

Expected: `0, 0, 1, 1, 1, 0, 0`. The lamp turns on below 40, not at 40, and turns off at 60.

### 3. A change that does not fit

> Propose making the shell 70 mm wide instead of 80. Do not apply it. Tell me what goes wrong and show the section.

| Check | Expected |
|---|---|
| Result | The board runs into the wall of the base: 76.8 mm³ of shared space |
| By hand | (18 − 14) × 8 × 2.4 = 76.8 |
| Second finding | The light sensor is 0.2 mm from the lid, where 0.5 mm is asked for |
| The project | Unchanged. The CAD page still shows 80 mm |

### 4. A change that fits

> Keep 70 mm and also move the board mount from 14 to 9. Check it again, then ask me before applying it.

Expected: no collision, and the assistant asks before it applies. After you agree, ask for samples 2 and 4 again: still off and on. Changing the shell does not change the firmware result.

### 5. A part that is too wide

> Propose a USB plug 16 mm wide. I agree to unlock the component sizes for this proposal.

Expected: refused by the rules, because the opening is 14 mm wide: (16 − 14) × 8 × 2.4 = 38.4 mm³ of shared space. Without the words that unlock the sizes, the tool answers `locked`.

### 6. Go back

> Undo the last change.

Expected: the shell is 80 mm again, and the content code (`contentHash`) starts with `8a634c68`, as at the start.

## What the assistant cannot do

- Approve a design. There is no tool for it. Where approval is needed, the tools answer `approval_required` and point to the page on this PC, where a person decides. The lamp project of this
  exercise needs no approval; plates and declared-part models do.
- State that a part was measured. Such a claim is refused with `measuredIsTheUsers`.
- Run commands, or read and write files of its own choice. No tool takes a command or a path.

## Reference pictures

The folder `pictures` holds what these steps looked like when our test runner did them. `manifest.json` gives, for every picture, its SHA-256, when it was taken, the sample, the lamp state, the
content code of the design and the exact programs. **No AI app took part in making them, and none is pictured.** Your pictures will show the same shapes; project and proposal codes will differ.

## What is not proven

- The light, the sensor and the lamp are simulated. Nothing was wired or measured.
- The sizes of the board, plug, LED and sensor are illustrative. Real parts have to be measured before anything is made.
- "Meets the rules" means that the distances entered into the project are kept. It says nothing about strength, heat, electrical safety or fitness for use.
- The collision results are for nominal sizes, without manufacturing tolerances.
- We have not yet run this exercise in a signed-in session of any AI app. The runner's results are not a substitute.

## Your data

- Projects are stored on the PC. The two programs open connections only to the PC itself (`127.0.0.1`); this was traced on Linux, not yet on Windows.
- **What the tools answer goes to the AI app**, and that app may send it to its provider: project names, sizes, notes, pictures and error messages. In this round `cad_capabilities` also returns folder
  paths, which can contain your Windows account name.
- While the CAD page is open, any program on the same PC can read projects and change drafts through it. Do not use this version on a shared PC.

## Remove the trial data

On a test account or virtual machine, discard it. Otherwise remove only what this exercise made:

1. Ask the assistant: *"What is the project id of Review trial 1, and what are the ids of the two light traces?"* The ids look like `d-…` and `t-…`.
2. Close the AI app and the CAD page completely.
3. In `%LOCALAPPDATA%\HardwareStudioAI\workspaces\v1\cad` delete exactly these files:
   - `docks\<project id>.json`
   - `traces\<trace id>.json`, one for each trace. If you had imported the same light series before, that file is shared with your other work: keep it.
4. Open the app again. "Review trial 1" is gone and your other projects are as they were.

One trace of the trial remains: `proposals\docks.json` lists the last proposals of all projects. It keeps the id of the deleted project and the sizes that were proposed, not its name. Do not edit
or delete that file while you have other projects, because it also holds what is waiting there. It keeps at most 200 entries and drops the oldest.

Removing the plugin or the app does not delete projects.
