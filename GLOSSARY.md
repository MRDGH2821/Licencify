# Licencify

A command-line tool that selects a licence or a proprietary notice for a project.

## Language

**Annotation**:
An `[[annotations]]` entry in `REUSE.toml` or `licencify.toml` binding a path pattern and precedence (`closest`, `aggregate`, or `override`) to copyright, licence, or `[annotations.licencify]` settings.
_Avoid_: subdir rule, `[[subdirs]]`

**Compliance check**:
The read-only `licencify check` verification of REUSE 3.3 compliance across covered files.
_Avoid_: scan, lint

**Covered file**:
A project file that requires copyright and licence information under the REUSE specification.

**Custom template**:
A licence wording file stored on the machine, in the user config directory or the project config directory.
_Avoid_: remote registry, GitHub licence API

**Manifest update**:
A change to a project's package metadata that records the selected licence.
_Avoid_: licence file

**Proprietary**:
A Licencify notice that the work is not under an open licence.
_Avoid_: Unlicense, unlicence, unlicense, UNLICENSED

**Snippet**:
An inline `SPDX-SnippetBegin` and `SPDX-SnippetEnd` block inside a covered file declaring distinct copyright or licence terms for part of that file.

**Synchronisation**:
Writing equivalent REUSE declarations from `licencify.toml` into `REUSE.toml` so external REUSE tools observe the same coverage.

**Unlicense**:
The public-domain dedication published at unlicense.org. `unlicence` and `unlicense` name this same licence. The stored identifier is `Unlicense`.
_Avoid_: proprietary, UNLICENSED
