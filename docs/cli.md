# Command-line interface

This document describes the behavior of the `vegapunk` binary as it is implemented today. It is a public contract: scripts and agents may rely on everything stated here.

## Commands

| Command | Effect |
|---|---|
| `vegapunk init` | Makes the current directory a Vegapunk project: creates `.vegapunk/project.toml` and prints the project report. |
| `vegapunk project` | Shows the project in the current directory: its manifest and what Vegapunk detects. Changes nothing. |
| `vegapunk doctor` | Checks whether Vegapunk can work with the project, and what is worth looking at. Changes nothing. Exit code 1 when a check is a problem. |
| `vegapunk config` | Changes one decision in the manifest: the layout, or an excluded directory. |

Every command works in the current directory only. None looks for a project in parent directories. The manifest and the detection rules are described in [docs/project.md](project.md).

Before a command, Vegapunk accepts two options:

| Option | Effect |
|---|---|
| `-h`, `--help` | Prints usage to standard output and exits with code 0. `vegapunk <command> --help` describes a command's options. |
| `-V`, `--version` | Prints `vegapunk <version>` to standard output and exits with code 0. It is accepted only before a command. |

There is no `help` command: use `--help`.

Arguments are read from left to right. `-h`/`--help` and `-V`/`--version` take effect as soon as they are read, and any arguments after them are ignored: `vegapunk --help deploy` prints help and exits with 0. Arguments before them are still checked: `vegapunk deploy --help` is a usage error. Option values are checked by the command when it runs, so `vegapunk init --name ' x' --help` prints help.

A group of short options is read one letter at a time, so `-hx` means `-h -x`: help takes effect at `h`, and the rest of the group is ignored, whatever it contains, including anything after `=` (`-h=1`). A letter before `h` is still checked: `vegapunk -xh` is a usage error. A long option is a single token, so `--help=1` is a usage error.

Any other invocation is a usage error:

- **No arguments:** usage is printed to standard error, with exit code 2. `vegapunk --` with nothing after the separator behaves the same way.
- **Unknown argument or command:** standard error gets a message that names the offending input, suggests a correction when a similar option exists, and points to `--help`. Exit code 2. Nothing is written to standard output.

### `vegapunk init`

```
Usage: vegapunk init [OPTIONS]

Options:
      --name <NAME>      The project name [default: the directory's name]
      --layout <LAYOUT>  Record the layout instead of detecting it [possible values: single, monorepo]
      --exclude <PATH>   Do not detect inside this directory (repeatable)
      --interactive      Ask what detection cannot settle; read the answers from standard input
      --json             Print the report as one JSON object
  -h, --help             Print help
```

After the arguments are parsed (exit code 2) and the current directory is read (exit code 3), `init` checks, in this order, and stops at the first problem:

1. **The project name**, from `--name` or else the name of the current directory. It must follow the [name rules](project.md#keys). A name that breaks them, or a directory name that is not valid UTF-8, is a usage error (exit code 2) whose message suggests `--name`. Use `--name=-x` for a name that starts with `-`.
2. **Each excluded directory,** from `--exclude`, in the order given. It must follow the [exclusion rules](project.md#excluded-directories); the first invalid one is a usage error (exit code 2): `error: cannot exclude '<path>': <reason>`. A path given twice is recorded once. Use `--exclude=-x` for a path that starts with `-`.
3. **The manifest fits in 64 KiB.** Otherwise it is a usage error, and nothing is created.
4. **Nothing named `.vegapunk` exists** in the current directory: no directory, file, or symbolic link. Otherwise `init` changes nothing and exits with code 3.
5. **The current directory can be listed.** Otherwise exit code 3. Detection skips the excluded directories.
6. **The layout is settled.** `--layout single` or `--layout monorepo` is a decision, and the manifest records it. Without it, detection decides when the files settle the question, and that observation is not recorded. When there are no projects yet, as in an empty directory, there is nothing to decide, and the manifest has no layout. Otherwise `init` writes nothing, explains on standard error what it found, and exits with code 2, as for a missing required argument:

```
error: cannot tell whether this directory is one project or a monorepo
Projects were found in more than one directory, and no workspace file declares them:
  .          Python    pyproject.toml
  frontend   Node.js   frontend/package.json
Answer with one of:
  vegapunk init --layout monorepo
  vegapunk init --layout single
Or exclude directories that are not part of the project, such as test fixtures:
  vegapunk init --exclude <directory>
Or answer one question at a time:
  vegapunk init --interactive
```

The suggested commands repeat `--name`, the excluded directories, sorted and each once, and `--json` when they were given, each value quoted for a POSIX shell. The other reasons are a workspace file with projects in fewer than two directories, and an incomplete detection, which lists its gaps. When some listed directories have names that suggest examples or test fixtures ([suggested exclusions](project.md#suggested-exclusions)), a line after the exclusion command names them, for example `By their names, these may be examples or test fixtures: tests/fixtures/legacy`. It never applies them. The message always ends with the [interview](#vegapunk-init---interactive), `vegapunk init --interactive`, with the same repeated options.

Then `init` creates the directory `.vegapunk` and the file `.vegapunk/project.toml`, and nothing else. It writes the manifest to a temporary file and renames it, so `project.toml` is never partially written, and it flushes the file and both directories to disk before it reports success. It prints `Created .vegapunk/project.toml`, an empty line, and the [text report](#text-report); with `--json`, it prints only the [JSON report](#json-report).

`init` is all or nothing:

- If any step fails after `.vegapunk` was created, including writing the report, `init` removes what it created, reports the cause, and exits with code 3. If the removal fails too, the message names what was left. Standard output may already hold part of the report, so check the exit code before using it.
- If `init` is killed, `.vegapunk` may remain without a manifest, with a temporary file, or with a complete manifest, but never with a partial one. The next `init` refuses and says to remove `.vegapunk`, and `vegapunk project` and `vegapunk config` say the same when `.vegapunk` has no manifest.
- A reader that closes standard output early is not a failure: the manifest stays, and `init` exits with code 0.

#### `vegapunk init --interactive`

`--interactive` asks, one question at a time, what the options and the files leave open, and records the answers as the equivalent options would ([ADR-007](adr/007-questions-only-when-asked.md)). Without it, `init` never reads standard input and never asks, whether or not it runs in a terminal. Questions and what they show go to standard error, so `--json` still prints only the report on standard output. Answers are read from standard input, one line each, whether or not it is a terminal: a person types them, and a script can pipe them.

Before the first question, `init --interactive` makes the checks of `init`, in the same order and with the same messages and exit codes: the name from `--name`, when given; each `--exclude`; the size of the manifest the options give, named by `--name`, else by the directory's name, or by a one-character name when that name is invalid; that nothing named `.vegapunk` exists; and that the directory can be listed. A directory name that breaks the name rules is not an error here, because the name is asked. Then it asks, each only when needed:

1. **The name,** when `--name` is not given: `Project name [<directory name>]: `. An empty answer takes the directory's name. When that name breaks the [name rules](project.md#keys), the question is `Project name: `, and an answer is required.
2. **The excluded directories,** when `--layout` is not given, the layout is undecided for any reason but that there are no projects, and some component directory can be given to `--exclude` as it is. The question shows why the layout is undecided, with a number before each such directory, and the numbers of the [suggested exclusions](project.md#suggested-exclusions). The answer is any of the numbers, separated by spaces or tabs, or nothing for none. Detection runs again when any directory was chosen. To exclude a directory that is not listed, such as the parent of several fixtures, use `--exclude`.
3. **The layout,** when `--layout` is not given and the layout is still undecided for any reason but that there are no projects. Unless the excluded directories were just answered with nothing, it first shows why the layout is undecided, without numbers. The answer is `1` or `single`, or `2` or `monorepo`, the words ignoring the case of ASCII letters.

After the last answer, `init` checks the size of the manifest the decisions give: a manifest larger than 64 KiB stops it with that usage error and no `Same as:` line, so that no printed command records a manifest Vegapunk refuses. Then it prints `Same as: ` and the equivalent command: `vegapunk init`, then `--layout <value>` when a layout was decided, `--name=<name>`, each excluded directory as `--exclude=<path>`, sorted and each once, and `--json` when it was given, quoted as the suggested commands are. Then it checks that the project directory is still the one it started in, without following a symbolic link: a directory moved or replaced while it asked stops it with `error: the project directory was moved or replaced while init was asking, so init created nothing` and exit code 3. Finally it runs as that command, from its first check: the manifest and the report, or the error, are those the command gives in the same tree at that moment. Nothing is created before the last answer, so stopping `init` while it asks, by any means, leaves nothing behind. When no question was needed, there is no `Same as:` line. When detection fails after the excluded directories are answered, the interview ends there, with the equivalent command of the decisions made so far and its error.

In the tree of the example above, with `api/Cargo.toml`, `web/package.json`, and `examples/demo/package.json` in a directory `shop`, and the answers nothing, `2`, and `monorepo`, standard error holds exactly this. Piped answers are not echoed, so each prompt is followed directly by what comes next:

```
Project name [shop]: Projects were found in more than one directory, and no workspace file declares them:
  1  api             Rust      api/Cargo.toml
  2  examples/demo   Node.js   examples/demo/package.json
  3  web             Node.js   web/package.json
Which of these directories are not part of the project, such as examples or test fixtures?
Suggested by their names: 2
Numbers separated by spaces, or nothing for none: Projects were found in more than one directory, and no workspace file declares them:
  api   Rust      api/Cargo.toml
  web   Node.js   web/package.json
Is this one project or a monorepo?
  1  single     one project
  2  monorepo   several projects in one repository
Answer with a number or a name: Same as: vegapunk init --layout monorepo --name='shop' --exclude='examples/demo'
```

An answer is the line without its ending, `\n` or `\r\n`, and without surrounding spaces and tabs. After an invalid answer, `init` writes `Invalid answer: <reason>` and a line break, then asks the same question again, without showing the explanation again; with piped answers, the reason follows the prompt on the same line. After a third invalid answer, the error follows the reason. Everything shown that comes from the repository or from an answer is escaped as diagnostics are. `init` stops, creates nothing, and exits with:

- code 2 after a third invalid answer to one question: `error: no valid answer for the layout after 3 attempts`;
- code 2 when standard input ends before a question is answered: `error: standard input ended with no answer for the project name`;
- code 2 for an answer longer than 4,096 bytes: `error: an answer is longer than 4,096 bytes`. Its line buffer never holds more than 4,098 bytes, and it stops waiting for a line as soon as the line cannot end within the limit;
- code 3 when standard input cannot be read, including when it is not open for reading, and when a question, a reason, or the equivalent command cannot be written to standard error, including when it is not open for writing. It then reads no further answer.

An answer that is not valid UTF-8 is invalid. `init` reads standard input in blocks, so it may consume part of what follows its last answer, which is then not left for another reader. Questions sent to `/dev/null` are discarded as asked. A closed standard input or standard error is reopened on `/dev/null` by the Rust runtime when Vegapunk starts, so `<&-` reads as ended input and `2>&-` discards the questions.

### `vegapunk project`

```
Usage: vegapunk project [OPTIONS]

Options:
      --json  Print the report as one JSON object
  -h, --help  Print help
```

`project` reads and validates the manifest, runs detection, prints the [text report](#text-report) or, with `--json`, the [JSON report](#json-report), and exits with code 0. It creates, changes, and deletes nothing.

It fails with exit code 3 when:

- there is no manifest. The message suggests `vegapunk init`, or, when `.vegapunk` exists without a manifest, removing `.vegapunk` after an interrupted `init`.
- `.vegapunk` is not a directory, or `.vegapunk/project.toml` is not a regular file. Symbolic links, FIFOs, and devices are refused without being opened.
- the manifest is invalid. The message names the file, the line and column when they are known, and the problem, and never reproduces a line of the manifest:

```
error: invalid manifest .vegapunk/project.toml:1:10: schema 1 is not supported; this version reads schema 0
```

### `vegapunk doctor`

```
Usage: vegapunk doctor [OPTIONS]

Options:
      --json  Print the report as one JSON object
  -h, --help  Print help
```

`doctor` says whether Vegapunk can work with the project in the current directory as it is, and what is worth looking at, with advice for each ([Spec 005](../specs/005-project-doctor/spec.md)). It reads what `vegapunk project` reads, and checks whether anything is at `.vegapunk/project.toml.tmp`, without opening it and only inside a `.vegapunk` that is a directory. It creates, changes, and deletes nothing.

**Exit code 0, with the report written in full, certifies three things:** the manifest is valid, the layout is decided, by the manifest or by detection, and no interrupted Vegapunk command left anything behind. A check of one of them that fails is a `problem`, and `doctor` exits with code 1. Every other check is advice: a `warning` never changes the exit code, and neither does `unknown`, used when a check cannot be judged because the manifest is not valid or a detection gap could hide what it looks for. A missing or broken manifest is not an error of the command: it is reported, and the other checks still run, with no excluded directories. `doctor` fails with exit code 3, with the message `vegapunk project` gives, when the manifest cannot be read for another reason, when the project directory cannot be read or listed, and when the report cannot be written; a reader that closes standard output early still gets exit code 0. A standard output that is closed or opened read-only discards the report without an error, the [known limitation](#output) of every command, so `doctor` then still exits with the code of its checks.

The checks, in order:

| Identifier | Title | `ok` | Otherwise |
|---|---|---|---|
| `manifest` | Manifest | The manifest is valid. | `problem`: missing, `.vegapunk` without a manifest, invalid, or of the wrong file type, with the first line of the error `vegapunk project` gives and advice for that case. |
| `manifest_form` | Manifest form | The manifest is in the form Vegapunk writes. | `warning`: `vegapunk config` will refuse to change it and print the edit to make by hand. `unknown` without a valid manifest. |
| `temporary` | Temporary file | Nothing is at `.vegapunk/project.toml.tmp`. | `problem`: something is, and `vegapunk config` refuses to change the manifest until it is removed. `unknown` when it cannot be checked, for example because `.vegapunk` is not a directory. |
| `layout` | Layout | The layout is recorded, detection settles it, or there are no projects yet. | `problem`: undecided, with the commands or the edit that decide it, for the manifest's state. |
| `layout_agreement` | Recorded layout | The recorded layout agrees with detection, or nothing is recorded, or detection does not settle it. | `warning`: the manifest records one layout and detection settles the other. `unknown` without a valid manifest. |
| `detection` | Detection | Detection is complete. | `warning`: incomplete, with each gap. |
| `exclusions` | Excluded directories | There are none, or each has an effect. | `warning`: some have no effect, because detection never meets them where excluding them would change anything ([docs/project.md](project.md#excluded-directories)). `unknown` without a valid manifest, or when a detection gap could hide one. |
| `version_control` | Version control | Version control is found in the project directory. | `warning`: none, or Git's head could not be verified. |
| `readme` | README | A README is found at the root, in `.github`, or in `docs`. | `warning`: none. |
| `license` | License | A license file is found at the root. | `warning`: none. |
| `ci` | CI | CI configuration is found at the places [repository discovery](project.md#ci) knows. | `warning`: none. |
| `agent_instructions` | Agent instructions | Instructions for coding agents are found, anywhere the walk goes or in `.claude`, `.cursor`, or `.github`. | `warning`: none; the advice names `AGENTS.md`. |

The repository checks report what discovery saw, by name, at the places its tables give; they do not read the files, and they say when an absence is expected, such as a project inside a larger repository, a license stated elsewhere, or CI configured outside the repository. A check that reports an absence is `unknown` instead when a gap could hide what it looks for: a gap from the walk's entry limit hides everything; a gap at another directory hides what lies in or below it, where the check looks; a gap at a file, such as an unparsable `Cargo.toml`, hides nothing it looks for. Whether a project must have CI, a license, or anything else depends on what it is, which capability profiles will decide. Test configuration, code-quality tools, and other documents are not judged.

The text report starts with `Project:   ` and the name, or `Project:   no valid manifest`, then one row per check: the status, the title, and the message, with the advice indented below. A message shows up to three evidence paths, then a count, as in `(+2 more)`. The last line counts problems, warnings, and unknowns, such as `Result: 1 problem, 2 warnings`, or says `Result: no problems`. In this repository, on its `main` branch:

```
Project:   vegapunk

Checks:
  ok        Manifest               valid, schema 0
  ok        Manifest form          in the form vegapunk writes
  ok        Temporary file         nothing at .vegapunk/project.toml.tmp
  ok        Layout                 single, detected from Cargo.toml
  ok        Recorded layout        no layout is recorded
  ok        Detection              complete
  ok        Excluded directories   none
  ok        Version control        Git, branch main: .git
  ok        README                 README: README.md
  ok        License                License: LICENSE
  ok        CI                     GitHub Actions: .github/workflows/ci.yml
  ok        Agent instructions     AGENTS.md, Claude Code: AGENTS.md, CLAUDE.md

Result: no problems
```

The JSON report is one object, indented with two spaces, followed by a newline, with every key always present, in this order: `version` (`0`, its own format version, which follows the [compatibility policy](project.md#compatibility)); `project`, an object with `name`, a string or `null` without a valid manifest; `checks`, each `{ "id", "title", "status", "message", "advice", "evidence" }` in the order above, where `status` is `ok`, `warning`, `problem`, or `unknown`, `advice` is an array of lines, empty when there is none, and `evidence` lists every path the check rests on, sorted; and `summary`, with the counts `problems`, `warnings`, and `unknown`. Strings hold the original text, except the message of a broken manifest, which is the diagnostic `vegapunk project` prints and is already escaped: JSON escapes it, and writes DEL, the C1 control characters, and bidirectional formatting characters as `\uXXXX`, so the raw output holds none of them, while the text report escapes them as diagnostics do. A message names what was found and shows at most three of its paths, then a count, in both reports; `evidence` lists them all.

### `vegapunk config`

```
Usage: vegapunk config <COMMAND>

Commands:
  set     Decide the layout
  unset   Leave the layout undecided
  add     Exclude a directory from detection
  remove  Stop excluding a directory

Options:
  -h, --help  Print help
```

| Command | Change |
|---|---|
| `vegapunk config set layout <single\|monorepo>` | Records the layout. |
| `vegapunk config unset layout` | Removes the recorded layout, so detection decides again. |
| `vegapunk config add exclude <PATH>` | Excludes a directory from detection. |
| `vegapunk config remove exclude <PATH>` | Stops excluding it. |

Each command makes one change to `.vegapunk/project.toml` in the current directory, following [ADR-005](adr/005-manifest-updates.md). `<PATH>` follows the [exclusion rules](project.md#excluded-directories); give a path that starts with `-` after `--`, as in `vegapunk config add exclude -- -x`. `vegapunk config` alone prints its help on standard error and exits with code 2. `config` has no `--json`: its one line and its exit code are its whole result, and `vegapunk project --json` shows the decisions.

`config` checks, in this order, and stops at the first problem:

1. **The arguments.** An unknown command, key, or layout, or a missing argument, is a usage error (exit code 2) reported by the argument parser.
2. **The path,** for `add` and `remove`. A path that breaks the exclusion rules is a usage error: `error: cannot exclude '<path>': <reason>`. This comes before the manifest is read, so the exit code does not depend on the directory.
3. **The current directory and the manifest,** as for [`vegapunk project`](#vegapunk-project): a missing or invalid manifest, or a `.vegapunk` or manifest of the wrong type, is exit code 3.
4. **Whether the change is already in effect.** If it is, `config` writes nothing, prints `No change:` and the reason, such as `No change: "examples" is already excluded`, and exits with code 0. This holds whatever the manifest looks like.
5. **The size.** A manifest that would be larger than 64 KiB is a usage error, and nothing changes.
6. **The form of the manifest.** `config` rewrites only a canonical manifest: exactly the bytes Vegapunk writes for its decisions. A comment or any other difference in formatting makes it refuse with exit code 3, because rewriting would lose that difference. The message gives the change to make by hand, worded by table and key so that it applies to any valid TOML form:

```
error: .vegapunk/project.toml differs from the form vegapunk writes, so vegapunk config will not rewrite it
Rewriting it would lose its comments or formatting.
Make the change by hand: in the project table, set layout = "single"
```

7. **Links.** `config` refuses, with the same edit by hand and exit code 3, a manifest that has other hard links, because replacing it would separate them.
8. **The temporary file.** If anything exists at `.vegapunk/project.toml.tmp`, `config` changes and removes nothing, says to remove it if an earlier command was interrupted, and exits with code 3.
9. **Owner and group.** `config` creates the temporary file and refuses, with the edit by hand and exit code 3, a manifest whose owner or group differs from the new file's, because replacing it would change them. It removes the temporary file first.

Then it writes the new manifest to `.vegapunk/project.toml.tmp`, gives it the manifest's read, write, and execute bits before writing, flushes it, opens it for reading, renames it onto `project.toml`, flushes `.vegapunk`, and prints one line, such as `Updated .vegapunk/project.toml: "examples" excluded`. Setuid, setgid, and sticky bits, access control lists, extended attributes, and file flags of the old manifest are not kept. Access rules the new file gets from `.vegapunk`, such as an inherited access control list, apply to it; if they leave it unreadable, `config` refuses before the rename, with `error: could not read back .vegapunk/project.toml.tmp`.

A failure says that the change was made when it was; a failure that does not say so changed nothing:

- **Before the rename,** the manifest is unchanged and the temporary file is removed. If it cannot be removed, the message names it, and every later `config` that would write reports it until it is removed. A change already in effect still succeeds.
- **After the rename,** if `.vegapunk` cannot be flushed to disk or the success line cannot be written, `config` exits with code 3 and adds that the change was made, and, in the first case, that it may not survive a crash.

Running the same command again is always safe: it makes at most the one change asked for. After a failure after the rename, it reports the change in effect. After a refusal, it refuses again until the cause, such as a comment, a hard link, another group, or a temporary file left behind, is removed. If `config` is killed while writing, by a signal or a file-size limit, the manifest is the old one or the new one, never partial, and the temporary file may remain.

`config` takes no lock. Like every command, it assumes that nothing else changes the project directory while it runs, including another `vegapunk config`: two that overlap can lose one change.

## Reports

Both commands print the same report. Detection is described in [docs/project.md](project.md#detection), and repository discovery in [docs/project.md](project.md#repository-discovery).

### Text report

```
Project:   acme-platform
Manifest:  .vegapunk/project.toml (schema 0)
Layout:    monorepo, detected from pnpm-workspace.yaml

Components:
  .              Node.js      package.json
                 pnpm         pnpm-workspace.yaml
  apps/web       Node.js      apps/web/package.json
                 TypeScript   apps/web/tsconfig.json
  infra          Terraform    infra/main.tf (+3 more)
  services/api   Rust         services/api/Cargo.toml

Repository:
  Version control      Git, branch main   .git
  CI                   GitHub Actions     .github/workflows/ci.yml, .github/workflows/release.yml
  Code quality         ESLint             apps/web/eslint.config.js
  Documents            License            LICENSE
                       README             README.md
  Not found:           test configuration, agent instructions

Detection: complete
```

- **Layout** is one of: a layout `recorded in .vegapunk/project.toml`; a layout `detected from` its evidence; `undecided: no projects found yet, nothing to decide`; or `undecided:` with the reason, followed by the `vegapunk config` commands that decide it.
- **Excluded** lists the excluded directories, each in double quotes with `"` and `\` escaped, when there are any.
- **Components** lists each component with its technologies and the files that prove them. Files matched by a pattern, such as `*.tf`, are shortened to the first with the count of the others. Without markers, the line reads `Components: none detected`.
- **Repository** lists the findings of [repository discovery](project.md#repository-discovery): one row per finding, with its category on the first row of each category, its name, and its evidence. Evidence shows up to three paths; with more, the first three and `(+N more)`. Git's name says its head: `Git, branch <name>`, `Git, detached HEAD`, `Git, head unknown`, or `Git, .git is a file`. A last `Not found:` row lists the categories without findings, followed by `(detection is incomplete)` when detection is incomplete, because a gap may hide markers. With no finding at all, the section is the line `Repository: nothing found`, with the same note when detection is incomplete.
- **Detection** is `complete`, or `incomplete` followed by one line per gap: `stopped at 100,000 entries in: <directory>`, `stopped at 1,000 entries in: <directory>` for a listed hidden directory, `could not read: <path>`, `too large to read: <file>`, or `could not parse: <file>`.

### JSON report

One JSON object, indented with two spaces, followed by a newline. Every key is always present, in this order:

| Key | Value |
|---|---|
| `version` | The report format version: `0`. It follows the [compatibility policy](project.md#compatibility) of the manifest, with its own number. |
| `project.name` | The project name. |
| `project.manifest` | `".vegapunk/project.toml"`. |
| `project.schema` | The manifest schema: `0`. |
| `layout.value` | `"single"`, `"monorepo"`, or `null` when undecided. |
| `layout.source` | `"manifest"` for a recorded decision, `"detection"`, or `null`. |
| `layout.evidence` | The files that prove a detected layout: the workspace declarations of a monorepo, or the project markers of a single project. Empty for a decision. |
| `layout.undecided` | `null` when there is a layout. Otherwise `"no_projects"`, `"several_projects"`, `"declared_without_projects"`, or `"incomplete"`. |
| `components` | Each component as `{ "path", "technologies": [{ "name", "evidence": [...] }] }`. |
| `repository.version_control` | Each finding as `{ "name", "evidence": [...], "head" }`. `head` is `{ "state", "branch" }` for Git, where `state` is `"branch"`, `"detached"`, `"unknown"`, or `"file"`, and `branch` is the branch name or `null`; it is `null` for the others. |
| `repository.ci`, `repository.test_configuration`, `repository.code_quality`, `repository.agent_instructions`, `repository.documents` | Each finding as `{ "name", "evidence": [...] }`, with every path of its evidence. An empty array means that no evidence was observed; it proves absence only when `detection.complete` is `true`. |
| `detection.excluded` | The excluded directories, sorted; `[]` when there are none. |
| `detection.complete` | `true` exactly when `detection.gaps` is empty. |
| `detection.gaps` | Each gap as `{ "kind", "path" }`, where `kind` is `"entry_limit"`, `"unreadable"`, `"too_large"`, or `"unparsable"`. |

Components are sorted by path, with `.` first, findings by name within their category, and every other list is sorted too, so the same tree always gives the same report. Paths are relative to the current directory and use `/`. Names that are not valid UTF-8 are shown with U+FFFD. DEL, the C1 control characters, and Unicode bidirectional formatting characters are written as `\uXXXX` escapes, so the raw output never holds them.

## Output

- Requested output (help, version, reports) goes to standard output. Diagnostics go to standard error. `--json` changes standard output only; diagnostics stay plain text.
- Output never contains ANSI escape sequences, whatever the terminal or environment variables such as `CLICOLOR_FORCE`. Control characters from arguments or from the repository, newline and tab included, are shown escaped in text, for example `\n` or `\u{1b}`, so an argument such as `"$(printf -- '--help=\nerror: forged')"` cannot add a line to a diagnostic. Unicode bidirectional formatting characters, such as U+202E, are escaped the same way, so a name cannot reorder what a terminal shows. JSON escapes control characters as JSON requires, and writes DEL, the C1 control characters, and bidirectional formatting characters as `\uXXXX` too, so the raw output holds none of them.
- If the reader closes standard output early, for example `vegapunk --help | head -1`, Vegapunk stops writing and exits with code 0 without printing anything.
- If writing to standard output fails for any other reason, such as a full disk, Vegapunk prints `error: could not write output: <cause>` to standard error and exits with code 3. `init` then removes what it created; `config` keeps its change and says so.
- **Known limitation:** if standard output is not open for writing, because it is closed (`vegapunk --help >&-`) or opened read-only (`vegapunk --help 1</dev/null`), the output is lost and Vegapunk exits with 0 without a message. The Rust standard library treats a closed standard output as a discarded stream. For `init`, the manifest is still created.

## Environment

Vegapunk reads no environment variables. It needs no API keys, tokens, `HOME`, or `PATH`, and it runs with an empty environment.

It reads standard input only for `init --interactive`.

It reads and writes files only inside the current directory, as described in [docs/project.md](project.md) and [docs/security.md](security.md). It opens no network connections and starts no processes.

## Exit codes

Decided in [ADR-003](adr/003-exit-code-contract.md). Defined in one place in the code: `vegapunk::Status` in `src/error.rs`.

| Code | Name | Meaning | Emitted today |
|---|---|---|---|
| 0 | Success | The command did what was asked. | Yes |
| 1 | Negative outcome | The command ran correctly but its result is negative, for example a check failed. | Yes: `vegapunk doctor`, when a check is a problem |
| 2 | Usage error | The invocation is invalid. Retrying it unchanged will not help. | Yes: an unknown or invalid argument, an invalid project name given by `--name` or taken from the directory, an invalid excluded directory, a manifest that would be larger than 64 KiB, a layout `init` cannot decide, and, for `init --interactive`, a third invalid answer, input that ends before an answer, and an answer longer than 4,096 bytes. |
| 3 | Runtime error | Vegapunk could not complete the operation. Retrying may help once the cause is fixed. | Yes: an existing `.vegapunk` during `init`; a missing or invalid manifest, an invalid name inside it included; a `.vegapunk` or manifest of the wrong file type; a current directory that cannot be read or listed; a manifest `config` will not replace, because it is not canonical, has other hard links, or has another owner or group; anything at `.vegapunk/project.toml.tmp`; and failed reads or writes, including those after `config` made its change, which the message reports, and, for `init --interactive`, standard input that cannot be read, questions that cannot be written, and a project directory moved or replaced while it asked. |
| 101 | Panic | A defect in Vegapunk. Never part of normal operation; please report it. | Must never happen |

Codes 4–63 are reserved. A new meaning must be documented here, through an ADR, before any release emits it. Vegapunk exits with no codes other than those listed above.
