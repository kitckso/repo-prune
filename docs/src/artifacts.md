# Supported Artifacts

Run `repo-prune --list-types` for the full current list. Includes everything
[kondo](https://github.com/tbillington/kondo) covers, plus additional Node/Python/mobile/web caches.

| Kind                  | Category  | Directory            | Description                       |
| --------------------- | --------- | -------------------- | --------------------------------- |
| `node-modules`        | Node      | `node_modules`       | Installed npm dependencies        |
| `next`                | Node      | `.next`              | Next.js build output              |
| `nuxt`                | Node      | `.nuxt`              | Nuxt build output                 |
| `svelte-kit`          | Node      | `.svelte-kit`        | SvelteKit build output            |
| `turbo`               | Node      | `.turbo`             | Turborepo cache                   |
| `parcel`              | Node      | `.parcel-cache`      | Parcel cache                      |
| `angular`             | Node      | `.angular`           | Angular cache                     |
| `astro`               | Node      | `.astro`             | Astro build output                |
| `android-build`       | Android   | `android/build`      | React Native Android build        |
| `android-gradle`      | Android   | `android/.gradle`    | React Native Android Gradle cache |
| `ios-build`           | iOS       | `ios/build`          | React Native iOS build            |
| `ios-derived-data`    | iOS       | `ios/DerivedData`    | React Native Xcode derived data   |
| `pods`                | iOS       | `Pods`               | CocoaPods dependencies            |
| `expo`                | Node      | `.expo`              | Expo cache                        |
| `metro`               | Node      | `.metro`             | Metro bundler cache               |
| `gradle-build`        | JVM       | `build`              | Gradle build output               |
| `cmake-build`         | C/C++     | `build`              | CMake build output                |
| `flutter-build`       | Dart      | `build`              | Flutter build output              |
| `xcode-build`         | iOS       | `build`              | Xcode build output                |
| `build`               | Web       | `build`              | Project build output              |
| `dist`                | Web       | `dist`               | Frontend distribution build       |
| `coverage`            | Coverage  | `coverage`           | Test coverage reports             |
| `rust-target`         | Rust      | `target`             | Cargo build output                |
| `maven-target`        | JVM       | `target`             | Maven build output                |
| `sbt-target`          | JVM       | `target`             | sbt build output                  |
| `sbt-project-target`  | JVM       | `project/target`     | sbt project build output          |
| `xwin-cache`          | Rust      | `.xwin-cache`        | cargo-xwin cache                  |
| `pycache`             | Python    | `__pycache__`        | Python bytecode cache             |
| `venv`                | Python    | `.venv`              | Python virtual environment        |
| `pytest`              | Python    | `.pytest_cache`      | pytest cache                      |
| `mypy`                | Python    | `.mypy_cache`        | mypy cache                        |
| `ruff`                | Python    | `.ruff_cache`        | ruff cache                        |
| `tox`                 | Python    | `.tox`               | tox environments                  |
| `nox`                 | Python    | `.nox`               | nox environments                  |
| `gradle`              | JVM       | `.gradle`            | Gradle cache                      |
| `cmake`               | C/C++     | `cmake-build-*`      | CMake build output                |
| `unity-library`       | Unity     | `Library`            | Unity library cache               |
| `unity-temp`          | Unity     | `Temp`               | Unity temporary files             |
| `unity-obj`           | Unity     | `Obj`                | Unity object cache                |
| `unity-logs`          | Unity     | `Logs`               | Unity logs                        |
| `unity-memory`        | Unity     | `MemoryCaptures`     | Unity memory captures             |
| `unity-build`         | Unity     | `Build`              | Unity build output                |
| `unity-builds`        | Unity     | `Builds`             | Unity build outputs               |
| `unreal-binaries`     | Unreal    | `Binaries`           | Unreal binaries                   |
| `unreal-build`        | Unreal    | `Build`              | Unreal build output               |
| `unreal-saved`        | Unreal    | `Saved`              | Unreal saved data                 |
| `unreal-ddc`          | Unreal    | `DerivedDataCache`   | Unreal derived data cache         |
| `unreal-intermediate` | Unreal    | `Intermediate`       | Unreal intermediate files         |
| `stack-work`          | Haskell   | `.stack-work`        | Stack build output                |
| `cabal-dist`          | Haskell   | `dist-newstyle`      | Cabal build output                |
| `dotnet-bin`          | .NET      | `bin`                | .NET build output                 |
| `dotnet-obj`          | .NET      | `obj`                | .NET intermediate objects         |
| `terraform`           | Terraform | `.terraform`         | Terraform providers cache         |
| `swift-build`         | Swift     | `.build`             | SwiftPM build output              |
| `dart-tool`           | Dart      | `.dart_tool`         | Dart/Flutter build cache          |
| `pypackages`          | Python    | `__pypackages__`     | PEP 582 packages                  |
| `pixi`                | Python    | `.pixi`              | Pixi environment                  |
| `ipynb-checkpoints`   | Jupyter   | `.ipynb_checkpoints` | Jupyter checkpoints               |
| `elixir-build`        | Elixir    | `_build`             | Mix build output                  |
| `elixir-tools`        | Elixir    | `.elixir-tools`      | Elixir tools cache                |
| `elixir-ls`           | Elixir    | `.elixir_ls`         | ElixirLS build output             |
| `elixir-lexical`      | Elixir    | `.lexical`           | Lexical build output              |
| `swift-pm`            | Swift     | `.swiftpm`           | SwiftPM workspace data            |
| `zig-cache`           | Zig       | `zig-cache`          | Zig cache                         |
| `zig-cache-dot`       | Zig       | `.zig-cache`         | Zig cache                         |
| `zig-out`             | Zig       | `zig-out`            | Zig build output                  |
| `godot`               | Godot     | `.godot`             | Godot import cache                |
| `flutter-ephemeral`   | Dart      | `ephemeral`          | Flutter ephemeral build files     |
| `egg-info`            | Python    | `*.egg-info`         | Setuptools metadata               |
| `ios-symlinks`        | iOS       | `.symlinks`          | CocoaPods plugin symlinks         |
| `android-cxx`         | Android   | `.cxx`               | Android NDK build cache           |
| `xcode-derived-data`  | iOS       | `DerivedData`        | Xcode derived data                |
| `cmake-out`           | C/C++     | `out`                | CMake build output                |
| `cmake-build-variant` | C/C++     | `build-*`            | CMake build variant               |
| `clangd-cache`        | C/C++     | `.cache/clangd`      | clangd index cache                |
| `go-vendor`           | Go        | `vendor`             | Vendored Go dependencies          |
| `php-vendor`          | PHP       | `vendor`             | Vendored Composer dependencies    |

## How detection works

Rules live in `src/artifacts.rs` as declarative data: a directory name pattern (`OneOf`, `Prefix`,
`Suffix`) plus optional context checks (`ParentHas`, `ParentHasAny`, `ParentHasSuffix`,
`ParentHasDir`, `AncestorHas`, `AncestorDirIs`, `SelfHas`). The first matching rule wins, and
detection stops at a matched artifact so nested artifacts are counted once as the outer directory.

Some names are only matched when project files confirm them (for example `target` requires
`Cargo.toml`, `pom.xml`, or `build.sbt`; `venv` requires `pyvenv.cfg`; `cmake-build-*` requires
`CMakeCache.txt` or `CMakeLists.txt`; React Native paths require `package.json` with `android/` or
`ios/`; Xcode build dirs require an `.xcodeproj`/`.xcworkspace` neighbor).

### Adding a new artifact

1. Add a `kind!(...)` entry in `src/artifacts.rs`.
2. Add a `Rule` entry to `RULES` with a name pattern and any project-marker checks.
3. Add a test or check it with `repo-prune --list .`.

`--list-types` and type filtering are derived from `RULES`, so there is no second list to maintain.
