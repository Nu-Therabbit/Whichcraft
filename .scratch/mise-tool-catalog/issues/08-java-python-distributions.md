# Java (and maybe Python) distribution picker

Status: resolved
Type: task
Spec: [Developer Tool Catalog and Managed Installations](../spec.md) — Distribution and version identity
Blocked by: 03, 04, 06

## Outcome

The version view shows a distribution control for Java, and for Python only if ticket 04 qualified PyPy. Its options are the qualified full-JDK distributions, with Temurin as the default. Tool Profile pins can install any distribution whose implementor maps without ambiguity.

User stories: 14–17, 19, 25. The spec is the source of truth.

## Acceptance

- The distribution list comes from ticket 04's qualified set, and Temurin is preselected. No JRE, JavaFX, NIK, lite or JCEF variants are offered. Tools without meaningful alternatives show no control.
- Changing the distribution clears the selected version, size result and outstanding request binding. A late response for the previous distribution is discarded.
- Installed Java from any qualified distribution appears in the Java tool sheet through the existing JDK probe, with its vendor shown.
- The existing Temurin Update action is offered only for applicable managed installations. Adding a release of another qualified distribution uses its picker so it cannot be switched to Temurin by an update offer.
- The `IMPLEMENTOR` → distribution table lives in the domain (from ticket 04). `remote_for_pin` uses it in place of the Temurin-only check. Ambiguous or unmapped implementors stay not installable, and the existing message is kept.
- Python is in scope only if ticket 04 found that PyPy installs. If so, these come first, before any Python distribution control appears:
  - The Python probe (`tools/probes.rs`) reports the implementation as the vendor (CPython or PyPy), using the evidence from ticket 04.
  - Existing CPython installs and pins still read as before.

  - Legacy pins with vendor `Python` follow the spec's evidence rule:
    - When the pin's `preferred_root` exists, the probe of that root sets the implementation, and the pin resolves only to that implementation.
    - When the pin has no `preferred_root`, or the root is gone, the pin is shown as not usable with the reason from the spec. It is neither matched by version nor installed.
    - `resolve_pin`'s fallback to the first installation with the same version is not used for these pins.
    - One domain function decides what a legacy pin means, and `resolve_pin`, `pin_means`, `profiles_using`, `repoint_profiles` and missing pins all use it.
    - A legacy pin means an installation only when the version matches and its `preferred_root` is that root. Repointing it writes the target's implementation as the vendor.
    - A legacy pin without evidence and with a matching version is listed in the Uninstall review as "may refer to this installation".
  - New pins store `CPython` or `PyPy` as the vendor.

  Tests cover the four criteria in the spec: install, probe, readback after restart, and a Tool Profile pin round-trip. They also cover a legacy `Python` pin in four cases:
  - The root exists and is CPython, and a PyPy installation of the same version is also present. The pin must resolve to CPython.
  - The root exists and is PyPy, and a CPython installation of the same version is also present. The pin must resolve to PyPy.
  - The root is gone, and a CPython installation of the same version is present. The pin must show as not usable.
  - The pin has no root. The pin must show as not usable.

  The same four cases also run through the Uninstall review (`uninstall.rs`, `profiles_using`) and through the update repoint (`repoint_profiles`). They check that an evidenced pin is counted and moved to the right installation, and that a pin without evidence appears as "may refer to" and is not moved.
- Existing Temurin installs and saved pins work without reinstalling.
- Tests cover distribution switching mid-load, exact token round-trip for `zulu-…` and bare versions, pin mapping (including the Oracle ambiguity), and the Java sheet listing two distributions of the same major version.

## Comments

- 2026-11-20: Distribution picker, the `IMPLEMENTOR` table (`domain/profiles.rs`), `remote_for_pin`, the PyPy probe and legacy `Python` pin handling are implemented, with the four legacy-pin cases tested at domain level. Missing: those cases through the application-level Uninstall review and repoint; a Java sheet test listing two distributions of one major version; a unit test of `pypy_release` parsing. Note that `oracle` and `openjdk` are offered in the picker but are not installable from a pin (ambiguous implementor).
- 2026-11-20: Added the legacy `Python` pin cases through the Uninstall review and repoint at application level, a `pypy_release` unit test, and a shell test with two Java distributions of one major version that never switches the Selection.
