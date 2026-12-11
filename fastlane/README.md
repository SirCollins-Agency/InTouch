fastlane documentation
----

# Installation

Make sure you have the latest version of the Xcode command line tools installed:

```sh
xcode-select --install
```

For _fastlane_ installation instructions, see [Installing _fastlane_](https://docs.fastlane.tools/#installing-fastlane)

# Available Actions

## Android

### android test

```sh
[bundle exec] fastlane android test
```

Run the JVM unit tests

### android lint

```sh
[bundle exec] fastlane android lint
```

Run Android lint

### android build

```sh
[bundle exec] fastlane android build
```

Build a distributable APK and write its SHA-256 checksum

  fastlane android build variant:release

### android release

```sh
[bundle exec] fastlane android release
```

Build, then publish the APK and checksum as a GitHub Release

  GITHUB_TOKEN=... fastlane android release tag:v0.1.0

### android republish

```sh
[bundle exec] fastlane android republish
```

Re-upload the locally staged artifacts to an existing GitHub Release

----

This README.md is auto-generated and will be re-generated every time [_fastlane_](https://fastlane.tools) is run.

More information about _fastlane_ can be found on [fastlane.tools](https://fastlane.tools).

The documentation of _fastlane_ can be found on [docs.fastlane.tools](https://docs.fastlane.tools).
