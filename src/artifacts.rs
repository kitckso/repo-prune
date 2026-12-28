use std::fs;
use std::path::Path;

/// A kind of removable build artifact / cache directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArtifactKind {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

impl ArtifactKind {
    const fn new(
        id: &'static str,
        label: &'static str,
        category: &'static str,
        description: &'static str,
    ) -> Self {
        Self {
            id,
            label,
            category,
            description,
        }
    }

    /// Whether a user query (type filter or TUI filter) refers to this kind.
    pub fn matches_query(&self, query: &str) -> bool {
        let query = query.trim().to_ascii_lowercase();
        if query.is_empty() {
            return true;
        }
        self.id.to_ascii_lowercase().contains(&query)
            || self.label.to_ascii_lowercase().contains(&query)
            || self.category.to_ascii_lowercase().contains(&query)
    }
}

// ---------------------------------------------------------------------------
// kinds
// ---------------------------------------------------------------------------

macro_rules! kind {
    ($name:ident, $id:literal, $label:literal, $cat:literal, $desc:literal) => {
        pub static $name: ArtifactKind = ArtifactKind::new($id, $label, $cat, $desc);
    };
}

kind!(
    NODE_MODULES,
    "node-modules",
    "node_modules",
    "Node",
    "Installed npm dependencies"
);
kind!(NEXT, "next", ".next", "Node", "Next.js build output");
kind!(NUXT, "nuxt", ".nuxt", "Node", "Nuxt build output");
kind!(
    SVELTE_KIT,
    "svelte-kit",
    ".svelte-kit",
    "Node",
    "SvelteKit build output"
);
kind!(TURBO, "turbo", ".turbo", "Node", "Turborepo cache");
kind!(PARCEL, "parcel", ".parcel-cache", "Node", "Parcel cache");
kind!(ANGULAR, "angular", ".angular", "Node", "Angular cache");
kind!(ASTRO, "astro", ".astro", "Node", "Astro build output");
kind!(DIST, "dist", "dist", "Web", "Frontend distribution build");
kind!(BUILD, "build", "build", "Web", "Project build output");
kind!(
    COVERAGE,
    "coverage",
    "coverage",
    "Coverage",
    "Test coverage reports"
);
kind!(
    RUST_TARGET,
    "rust-target",
    "target",
    "Rust",
    "Cargo build output"
);
kind!(
    PYCACHE,
    "pycache",
    "__pycache__",
    "Python",
    "Python bytecode cache"
);
kind!(
    VENV,
    "venv",
    ".venv",
    "Python",
    "Python virtual environment"
);
kind!(PYTEST, "pytest", ".pytest_cache", "Python", "pytest cache");
kind!(MYPY, "mypy", ".mypy_cache", "Python", "mypy cache");
kind!(RUFF, "ruff", ".ruff_cache", "Python", "ruff cache");
kind!(TOX, "tox", ".tox", "Python", "tox environments");
kind!(NOX, "nox", ".nox", "Python", "nox environments");
kind!(GRADLE, "gradle", ".gradle", "JVM", "Gradle cache");
kind!(
    GRADLE_BUILD,
    "gradle-build",
    "build",
    "JVM",
    "Gradle build output"
);
kind!(
    CMAKE,
    "cmake",
    "cmake-build-*",
    "C/C++",
    "CMake build output"
);
kind!(
    TERRAFORM,
    "terraform",
    ".terraform",
    "Terraform",
    "Terraform providers cache"
);
kind!(PODS, "pods", "Pods", "iOS", "CocoaPods dependencies");
kind!(
    SWIFT_BUILD,
    "swift-build",
    ".build",
    "Swift",
    "SwiftPM build output"
);
kind!(
    DART_TOOL,
    "dart-tool",
    ".dart_tool",
    "Dart",
    "Dart/Flutter build cache"
);
kind!(
    GO_VENDOR,
    "go-vendor",
    "vendor",
    "Go",
    "Vendored Go dependencies"
);
kind!(
    PHP_VENDOR,
    "php-vendor",
    "vendor",
    "PHP",
    "Vendored Composer dependencies"
);

kind!(
    XWIN_CACHE,
    "xwin-cache",
    ".xwin-cache",
    "Rust",
    "cargo-xwin cache"
);
kind!(
    MAVEN_TARGET,
    "maven-target",
    "target",
    "JVM",
    "Maven build output"
);
kind!(
    SBT_TARGET,
    "sbt-target",
    "target",
    "JVM",
    "sbt build output"
);
kind!(
    SBT_PROJECT_TARGET,
    "sbt-project-target",
    "project/target",
    "JVM",
    "sbt project build output"
);
kind!(
    CMAKE_BUILD,
    "cmake-build",
    "build",
    "C/C++",
    "CMake build output"
);
kind!(
    RN_ANDROID_BUILD,
    "android-build",
    "android/build",
    "Android",
    "React Native Android build"
);
kind!(
    RN_ANDROID_GRADLE,
    "android-gradle",
    "android/.gradle",
    "Android",
    "React Native Android Gradle cache"
);
kind!(
    RN_IOS_BUILD,
    "ios-build",
    "ios/build",
    "iOS",
    "React Native iOS build"
);
kind!(
    RN_IOS_DERIVED_DATA,
    "ios-derived-data",
    "ios/DerivedData",
    "iOS",
    "React Native Xcode derived data"
);
kind!(EXPO, "expo", ".expo", "Node", "Expo cache");
kind!(METRO, "metro", ".metro", "Node", "Metro bundler cache");
kind!(
    UNITY_LIBRARY,
    "unity-library",
    "Library",
    "Unity",
    "Unity library cache"
);
kind!(
    UNITY_TEMP,
    "unity-temp",
    "Temp",
    "Unity",
    "Unity temporary files"
);
kind!(UNITY_OBJ, "unity-obj", "Obj", "Unity", "Unity object cache");
kind!(UNITY_LOGS, "unity-logs", "Logs", "Unity", "Unity logs");
kind!(
    UNITY_MEMORY,
    "unity-memory",
    "MemoryCaptures",
    "Unity",
    "Unity memory captures"
);
kind!(
    UNITY_BUILD,
    "unity-build",
    "Build",
    "Unity",
    "Unity build output"
);
kind!(
    UNITY_BUILDS,
    "unity-builds",
    "Builds",
    "Unity",
    "Unity build outputs"
);
kind!(
    UNREAL_BINARIES,
    "unreal-binaries",
    "Binaries",
    "Unreal",
    "Unreal binaries"
);
kind!(
    UNREAL_BUILD,
    "unreal-build",
    "Build",
    "Unreal",
    "Unreal build output"
);
kind!(
    UNREAL_SAVED,
    "unreal-saved",
    "Saved",
    "Unreal",
    "Unreal saved data"
);
kind!(
    UNREAL_DDC,
    "unreal-ddc",
    "DerivedDataCache",
    "Unreal",
    "Unreal derived data cache"
);
kind!(
    UNREAL_INTERMEDIATE,
    "unreal-intermediate",
    "Intermediate",
    "Unreal",
    "Unreal intermediate files"
);
kind!(
    STACK_WORK,
    "stack-work",
    ".stack-work",
    "Haskell",
    "Stack build output"
);
kind!(
    CABAL_DIST,
    "cabal-dist",
    "dist-newstyle",
    "Haskell",
    "Cabal build output"
);
kind!(DOTNET_BIN, "dotnet-bin", "bin", ".NET", ".NET build output");
kind!(
    DOTNET_OBJ,
    "dotnet-obj",
    "obj",
    ".NET",
    ".NET intermediate objects"
);
kind!(
    PYPACKAGES,
    "pypackages",
    "__pypackages__",
    "Python",
    "PEP 582 packages"
);
kind!(PIXI, "pixi", ".pixi", "Python", "Pixi environment");
kind!(
    JUPYTER_CHECKPOINTS,
    "ipynb-checkpoints",
    ".ipynb_checkpoints",
    "Jupyter",
    "Jupyter checkpoints"
);
kind!(
    ELIXIR_BUILD,
    "elixir-build",
    "_build",
    "Elixir",
    "Mix build output"
);
kind!(
    ELIXIR_TOOLS,
    "elixir-tools",
    ".elixir-tools",
    "Elixir",
    "Elixir tools cache"
);
kind!(
    ELIXIR_LS,
    "elixir-ls",
    ".elixir_ls",
    "Elixir",
    "ElixirLS build output"
);
kind!(
    ELIXIR_LEXICAL,
    "elixir-lexical",
    ".lexical",
    "Elixir",
    "Lexical build output"
);
kind!(
    SWIFT_PM,
    "swift-pm",
    ".swiftpm",
    "Swift",
    "SwiftPM workspace data"
);
kind!(ZIG_CACHE, "zig-cache", "zig-cache", "Zig", "Zig cache");
kind!(
    ZIG_CACHE_DOT,
    "zig-cache-dot",
    ".zig-cache",
    "Zig",
    "Zig cache"
);
kind!(ZIG_OUT, "zig-out", "zig-out", "Zig", "Zig build output");
kind!(GODOT, "godot", ".godot", "Godot", "Godot import cache");
kind!(
    FLUTTER_BUILD,
    "flutter-build",
    "build",
    "Dart",
    "Flutter build output"
);
kind!(
    FLUTTER_EPHEMERAL,
    "flutter-ephemeral",
    "ephemeral",
    "Dart",
    "Flutter ephemeral build files"
);

kind!(
    EGG_INFO,
    "egg-info",
    "*.egg-info",
    "Python",
    "Setuptools metadata"
);
kind!(
    IOS_SYMLINKS,
    "ios-symlinks",
    ".symlinks",
    "iOS",
    "CocoaPods plugin symlinks"
);
kind!(
    ANDROID_CXX,
    "android-cxx",
    ".cxx",
    "Android",
    "Android NDK build cache"
);
kind!(
    XCODE_DERIVED_DATA,
    "xcode-derived-data",
    "DerivedData",
    "iOS",
    "Xcode derived data"
);
kind!(
    XCODE_BUILD,
    "xcode-build",
    "build",
    "iOS",
    "Xcode build output"
);
kind!(CMAKE_OUT, "cmake-out", "out", "C/C++", "CMake build output");
kind!(
    CMAKE_BUILD_VARIANT,
    "cmake-build-variant",
    "build-*",
    "C/C++",
    "CMake build variant"
);
kind!(
    CLANGD_CACHE,
    "clangd-cache",
    ".cache/clangd",
    "C/C++",
    "clangd index cache"
);

// ---------------------------------------------------------------------------
// declarative rules
// ---------------------------------------------------------------------------

/// How a rule recognizes a directory name.
#[derive(Debug, Clone, Copy)]
pub enum Name {
    OneOf(&'static [&'static str]),
    Prefix(&'static str),
    Suffix(&'static str),
}

/// A project-marker or context check attached to a rule.
#[derive(Debug, Clone, Copy)]
pub enum Check {
    /// A sibling file exists in the artifact's parent directory.
    ParentHas(&'static str),
    /// At least one of these sibling files exists in the parent directory.
    ParentHasAny(&'static [&'static str]),
    /// A sibling file name ends with this suffix (e.g. `.tf`).
    ParentHasSuffix(&'static str),
    /// A marker file exists inside the artifact directory itself.
    SelfHas(&'static str),
    /// A sibling directory with this name exists in the parent directory.
    ParentHasDir(&'static str),
    /// The ancestor `depth` levels up (1 = parent) contains this file.
    AncestorHas(u8, &'static str),
    /// The ancestor `depth` levels up (1 = parent) has this directory name.
    AncestorDirIs(u8, &'static str),
}

pub struct Rule {
    pub kind: ArtifactKind,
    pub name: Name,
    /// Every check must pass. Empty means no requirement.
    pub checks: &'static [Check],
    /// When non-empty, at least one check must pass.
    pub any_checks: &'static [Check],
}

impl Rule {
    pub fn matches(&self, dir: &Path) -> bool {
        let Some(file_name) = dir.file_name().and_then(|n| n.to_str()) else {
            return false;
        };
        let name_ok = match self.name {
            Name::OneOf(names) => names.contains(&file_name),
            Name::Prefix(prefix) => file_name.starts_with(prefix),
            Name::Suffix(suffix) => file_name.ends_with(suffix),
        };
        if !name_ok {
            return false;
        }
        self.checks.iter().all(|c| check(c, dir))
            && (self.any_checks.is_empty() || self.any_checks.iter().any(|c| check(c, dir)))
    }
}

fn parent(dir: &Path) -> Option<&Path> {
    dir.parent()
}

fn ancestor(dir: &Path, depth: u8) -> Option<&Path> {
    let mut current = dir;
    for _ in 0..depth {
        current = current.parent()?;
    }
    Some(current)
}

fn check(check: &Check, dir: &Path) -> bool {
    match check {
        Check::ParentHas(file) => parent(dir).map(|p| p.join(file).exists()).unwrap_or(false),
        Check::ParentHasAny(files) => files
            .iter()
            .any(|file| parent(dir).map(|p| p.join(file).exists()).unwrap_or(false)),
        Check::ParentHasSuffix(suffix) => parent(dir)
            .and_then(|p| fs::read_dir(p).ok())
            .map(|read| {
                read.flatten().any(|entry| {
                    entry
                        .file_name()
                        .to_str()
                        .map(|name| name.ends_with(suffix))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false),
        Check::SelfHas(file) => dir.join(file).exists(),
        Check::ParentHasDir(name) => parent(dir).map(|p| p.join(name).is_dir()).unwrap_or(false),
        Check::AncestorHas(depth, file) => ancestor(dir, *depth)
            .map(|p| p.join(file).exists())
            .unwrap_or(false),
        Check::AncestorDirIs(depth, name) => {
            ancestor(dir, *depth)
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                == Some(*name)
        }
    }
}

/// Registry of artifact rules. Add a rule here to support another artifact.
pub static RULES: &[Rule] = &[
    Rule {
        kind: NODE_MODULES,
        name: Name::OneOf(&["node_modules"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: NEXT,
        name: Name::OneOf(&[".next"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: NUXT,
        name: Name::OneOf(&[".nuxt"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: SVELTE_KIT,
        name: Name::OneOf(&[".svelte-kit"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: TURBO,
        name: Name::OneOf(&[".turbo"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: PARCEL,
        name: Name::OneOf(&[".parcel-cache"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: ANGULAR,
        name: Name::OneOf(&[".angular"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: ASTRO,
        name: Name::OneOf(&[".astro"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: RN_ANDROID_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[
            Check::AncestorDirIs(1, "android"),
            Check::AncestorHas(2, "package.json"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: RN_ANDROID_GRADLE,
        name: Name::OneOf(&[".gradle"]),
        checks: &[
            Check::AncestorDirIs(1, "android"),
            Check::AncestorHas(2, "package.json"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: RN_IOS_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[
            Check::AncestorDirIs(1, "ios"),
            Check::AncestorHas(2, "package.json"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: RN_IOS_DERIVED_DATA,
        name: Name::OneOf(&["DerivedData"]),
        checks: &[
            Check::AncestorDirIs(1, "ios"),
            Check::AncestorHas(2, "package.json"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: PODS,
        name: Name::OneOf(&["Pods"]),
        checks: &[
            Check::AncestorDirIs(1, "ios"),
            Check::AncestorHas(2, "package.json"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: EXPO,
        name: Name::OneOf(&[".expo"]),
        checks: &[Check::ParentHas("package.json")],
        any_checks: &[Check::ParentHasDir("android"), Check::ParentHasDir("ios")],
    },
    Rule {
        kind: METRO,
        name: Name::OneOf(&[".metro"]),
        checks: &[Check::ParentHas("package.json")],
        any_checks: &[Check::ParentHasDir("android"), Check::ParentHasDir("ios")],
    },
    Rule {
        kind: GRADLE_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[Check::ParentHasAny(&["build.gradle", "build.gradle.kts"])],
        any_checks: &[],
    },
    Rule {
        kind: CMAKE_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[Check::ParentHas("CMakeLists.txt")],
        any_checks: &[],
    },
    Rule {
        kind: FLUTTER_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[Check::ParentHas("pubspec.yaml")],
        any_checks: &[],
    },
    Rule {
        kind: XCODE_BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasSuffix(".xcodeproj"),
            Check::ParentHasSuffix(".xcworkspace"),
        ],
    },
    Rule {
        kind: BUILD,
        name: Name::OneOf(&["build"]),
        checks: &[Check::ParentHasAny(&[
            "package.json",
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
        ])],
        any_checks: &[],
    },
    Rule {
        kind: DIST,
        name: Name::OneOf(&["dist"]),
        checks: &[Check::ParentHas("package.json")],
        any_checks: &[],
    },
    Rule {
        kind: COVERAGE,
        name: Name::OneOf(&["coverage"]),
        checks: &[Check::ParentHasAny(&["package.json", "pyproject.toml"])],
        any_checks: &[],
    },
    Rule {
        kind: RUST_TARGET,
        name: Name::OneOf(&["target"]),
        checks: &[Check::ParentHas("Cargo.toml")],
        any_checks: &[],
    },
    Rule {
        kind: MAVEN_TARGET,
        name: Name::OneOf(&["target"]),
        checks: &[Check::ParentHas("pom.xml")],
        any_checks: &[],
    },
    Rule {
        kind: SBT_TARGET,
        name: Name::OneOf(&["target"]),
        checks: &[Check::ParentHas("build.sbt")],
        any_checks: &[],
    },
    Rule {
        kind: SBT_PROJECT_TARGET,
        name: Name::OneOf(&["target"]),
        checks: &[
            Check::AncestorDirIs(1, "project"),
            Check::AncestorHas(2, "build.sbt"),
        ],
        any_checks: &[],
    },
    Rule {
        kind: XWIN_CACHE,
        name: Name::OneOf(&[".xwin-cache"]),
        checks: &[Check::ParentHas("Cargo.toml")],
        any_checks: &[],
    },
    Rule {
        kind: PYCACHE,
        name: Name::OneOf(&["__pycache__"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: VENV,
        name: Name::OneOf(&[".venv", "venv"]),
        checks: &[Check::SelfHas("pyvenv.cfg")],
        any_checks: &[],
    },
    Rule {
        kind: PYTEST,
        name: Name::OneOf(&[".pytest_cache"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: MYPY,
        name: Name::OneOf(&[".mypy_cache"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: RUFF,
        name: Name::OneOf(&[".ruff_cache"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: TOX,
        name: Name::OneOf(&[".tox"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: NOX,
        name: Name::OneOf(&[".nox"]),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: GRADLE,
        name: Name::OneOf(&[".gradle"]),
        checks: &[Check::ParentHasAny(&["build.gradle", "build.gradle.kts"])],
        any_checks: &[],
    },
    Rule {
        kind: CMAKE,
        name: Name::Prefix("cmake-build-"),
        checks: &[],
        any_checks: &[
            Check::SelfHas("CMakeCache.txt"),
            Check::ParentHas("CMakeLists.txt"),
        ],
    },
    Rule {
        kind: UNITY_LIBRARY,
        name: Name::OneOf(&["Library"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_TEMP,
        name: Name::OneOf(&["Temp"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_OBJ,
        name: Name::OneOf(&["Obj"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_LOGS,
        name: Name::OneOf(&["Logs"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_MEMORY,
        name: Name::OneOf(&["MemoryCaptures"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_BUILD,
        name: Name::OneOf(&["Build"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNITY_BUILDS,
        name: Name::OneOf(&["Builds"]),
        checks: &[Check::ParentHas("Assembly-CSharp.csproj")],
        any_checks: &[],
    },
    Rule {
        kind: UNREAL_BINARIES,
        name: Name::OneOf(&["Binaries"]),
        checks: &[Check::ParentHasSuffix(".uproject")],
        any_checks: &[],
    },
    Rule {
        kind: UNREAL_BUILD,
        name: Name::OneOf(&["Build"]),
        checks: &[Check::ParentHasSuffix(".uproject")],
        any_checks: &[],
    },
    Rule {
        kind: UNREAL_SAVED,
        name: Name::OneOf(&["Saved"]),
        checks: &[Check::ParentHasSuffix(".uproject")],
        any_checks: &[],
    },
    Rule {
        kind: UNREAL_DDC,
        name: Name::OneOf(&["DerivedDataCache"]),
        checks: &[Check::ParentHasSuffix(".uproject")],
        any_checks: &[],
    },
    Rule {
        kind: UNREAL_INTERMEDIATE,
        name: Name::OneOf(&["Intermediate"]),
        checks: &[Check::ParentHasSuffix(".uproject")],
        any_checks: &[],
    },
    Rule {
        kind: STACK_WORK,
        name: Name::OneOf(&[".stack-work"]),
        checks: &[Check::ParentHas("stack.yaml")],
        any_checks: &[],
    },
    Rule {
        kind: CABAL_DIST,
        name: Name::OneOf(&["dist-newstyle"]),
        checks: &[Check::ParentHas("cabal.project")],
        any_checks: &[],
    },
    Rule {
        kind: DOTNET_BIN,
        name: Name::OneOf(&["bin"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasSuffix(".csproj"),
            Check::ParentHasSuffix(".fsproj"),
        ],
    },
    Rule {
        kind: DOTNET_OBJ,
        name: Name::OneOf(&["obj"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasSuffix(".csproj"),
            Check::ParentHasSuffix(".fsproj"),
        ],
    },
    Rule {
        kind: TERRAFORM,
        name: Name::OneOf(&[".terraform"]),
        checks: &[],
        any_checks: &[
            Check::ParentHas(".terraform.lock.hcl"),
            Check::ParentHasSuffix(".tf"),
        ],
    },
    Rule {
        kind: PODS,
        name: Name::OneOf(&["Pods"]),
        checks: &[Check::ParentHas("Podfile")],
        any_checks: &[],
    },
    Rule {
        kind: SWIFT_BUILD,
        name: Name::OneOf(&[".build"]),
        checks: &[Check::ParentHas("Package.swift")],
        any_checks: &[],
    },
    Rule {
        kind: DART_TOOL,
        name: Name::OneOf(&[".dart_tool"]),
        checks: &[Check::ParentHas("pubspec.yaml")],
        any_checks: &[],
    },
    Rule {
        kind: PYPACKAGES,
        name: Name::OneOf(&["__pypackages__"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasSuffix(".py"),
            Check::ParentHasAny(&["pyproject.toml", "setup.py", "requirements.txt"]),
        ],
    },
    Rule {
        kind: PIXI,
        name: Name::OneOf(&[".pixi"]),
        checks: &[Check::ParentHas("pixi.toml")],
        any_checks: &[],
    },
    Rule {
        kind: JUPYTER_CHECKPOINTS,
        name: Name::OneOf(&[".ipynb_checkpoints"]),
        checks: &[Check::ParentHasSuffix(".ipynb")],
        any_checks: &[],
    },
    Rule {
        kind: ELIXIR_BUILD,
        name: Name::OneOf(&["_build"]),
        checks: &[Check::ParentHas("mix.exs")],
        any_checks: &[],
    },
    Rule {
        kind: ELIXIR_TOOLS,
        name: Name::OneOf(&[".elixir-tools"]),
        checks: &[Check::ParentHas("mix.exs")],
        any_checks: &[],
    },
    Rule {
        kind: ELIXIR_LS,
        name: Name::OneOf(&[".elixir_ls"]),
        checks: &[Check::ParentHas("mix.exs")],
        any_checks: &[],
    },
    Rule {
        kind: ELIXIR_LEXICAL,
        name: Name::OneOf(&[".lexical"]),
        checks: &[Check::ParentHas("mix.exs")],
        any_checks: &[],
    },
    Rule {
        kind: SWIFT_PM,
        name: Name::OneOf(&[".swiftpm"]),
        checks: &[Check::ParentHas("Package.swift")],
        any_checks: &[],
    },
    Rule {
        kind: ZIG_CACHE,
        name: Name::OneOf(&["zig-cache"]),
        checks: &[Check::ParentHas("build.zig")],
        any_checks: &[],
    },
    Rule {
        kind: ZIG_CACHE_DOT,
        name: Name::OneOf(&[".zig-cache"]),
        checks: &[Check::ParentHas("build.zig")],
        any_checks: &[],
    },
    Rule {
        kind: ZIG_OUT,
        name: Name::OneOf(&["zig-out"]),
        checks: &[Check::ParentHas("build.zig")],
        any_checks: &[],
    },
    Rule {
        kind: GODOT,
        name: Name::OneOf(&[".godot"]),
        checks: &[Check::ParentHas("project.godot")],
        any_checks: &[],
    },
    Rule {
        kind: FLUTTER_EPHEMERAL,
        name: Name::OneOf(&["ephemeral"]),
        checks: &[
            Check::AncestorDirIs(1, "flutter"),
            Check::AncestorHas(3, "pubspec.yaml"),
        ],
        any_checks: &[
            Check::AncestorDirIs(2, "linux"),
            Check::AncestorDirIs(2, "windows"),
        ],
    },
    Rule {
        kind: EGG_INFO,
        name: Name::Suffix(".egg-info"),
        checks: &[],
        any_checks: &[],
    },
    Rule {
        kind: IOS_SYMLINKS,
        name: Name::OneOf(&[".symlinks"]),
        checks: &[Check::ParentHas("Podfile")],
        any_checks: &[],
    },
    Rule {
        kind: ANDROID_CXX,
        name: Name::OneOf(&[".cxx"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasAny(&["build.gradle", "build.gradle.kts"]),
            Check::ParentHas("CMakeLists.txt"),
        ],
    },
    Rule {
        kind: XCODE_DERIVED_DATA,
        name: Name::OneOf(&["DerivedData"]),
        checks: &[],
        any_checks: &[
            Check::ParentHasSuffix(".xcodeproj"),
            Check::ParentHasSuffix(".xcworkspace"),
        ],
    },
    Rule {
        kind: CMAKE_OUT,
        name: Name::OneOf(&["out"]),
        checks: &[Check::ParentHas("CMakeLists.txt")],
        any_checks: &[],
    },
    Rule {
        kind: CMAKE_BUILD_VARIANT,
        name: Name::Prefix("build-"),
        checks: &[],
        any_checks: &[
            Check::ParentHas("CMakeLists.txt"),
            Check::SelfHas("CMakeCache.txt"),
        ],
    },
    Rule {
        kind: CLANGD_CACHE,
        name: Name::OneOf(&["clangd"]),
        checks: &[Check::AncestorDirIs(1, ".cache")],
        any_checks: &[
            Check::AncestorHas(2, "CMakeLists.txt"),
            Check::AncestorHas(2, "compile_commands.json"),
        ],
    },
    Rule {
        kind: GO_VENDOR,
        name: Name::OneOf(&["vendor"]),
        checks: &[Check::ParentHas("go.mod")],
        any_checks: &[],
    },
    Rule {
        kind: PHP_VENDOR,
        name: Name::OneOf(&["vendor"]),
        checks: &[Check::ParentHas("composer.json")],
        any_checks: &[],
    },
];

/// Every supported kind, derived from the rule table in registry order.
pub fn all_kinds() -> Vec<ArtifactKind> {
    let mut kinds: Vec<ArtifactKind> = Vec::new();
    for rule in RULES {
        if !kinds.iter().any(|k| k.id == rule.kind.id) {
            kinds.push(rule.kind);
        }
    }
    kinds
}

/// Classify a directory as a removable artifact, if it matches a rule.
pub fn classify(dir: &Path) -> Option<ArtifactKind> {
    RULES
        .iter()
        .find(|rule| rule.matches(dir))
        .map(|rule| rule.kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("repo-prune-art-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rules_require_project_markers() {
        let root = temp_fixture("markers");
        let target = root.join("proj/target");
        fs::create_dir_all(&target).unwrap();
        assert!(classify(&target).is_none());

        fs::write(root.join("proj/Cargo.toml"), "[package]").unwrap();
        assert_eq!(classify(&target).map(|k| k.id), Some("rust-target"));

        let dist = root.join("web/dist");
        fs::create_dir_all(&dist).unwrap();
        assert!(classify(&dist).is_none());
        fs::write(root.join("web/package.json"), "{}").unwrap();
        assert_eq!(classify(&dist).map(|k| k.id), Some("dist"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn vendor_disambiguates_by_project_marker() {
        let root = temp_fixture("vendor");
        let go = root.join("goapp/vendor");
        fs::create_dir_all(&go).unwrap();
        fs::write(root.join("goapp/go.mod"), "module x").unwrap();
        assert_eq!(classify(&go).map(|k| k.id), Some("go-vendor"));

        let php = root.join("phpapp/vendor");
        fs::create_dir_all(&php).unwrap();
        fs::write(root.join("phpapp/composer.json"), "{}").unwrap();
        assert_eq!(classify(&php).map(|k| k.id), Some("php-vendor"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn prefix_venv_suffix_and_any_checks() {
        let root = temp_fixture("misc");
        // cmake prefix rule requires CMakeCache.txt
        let cmake = root.join("cmake-build-debug");
        fs::create_dir_all(&cmake).unwrap();
        assert!(classify(&cmake).is_none());
        fs::write(cmake.join("CMakeCache.txt"), "").unwrap();
        assert_eq!(classify(&cmake).map(|k| k.id), Some("cmake"));

        // bare venv without pyvenv.cfg must not match even in a Python project
        let pyvenv = root.join("pyproj/venv");
        fs::create_dir_all(&pyvenv).unwrap();
        fs::write(root.join("pyproj/pyproject.toml"), "[project]").unwrap();
        assert!(classify(&pyvenv).is_none());
        fs::write(pyvenv.join("pyvenv.cfg"), "home = /usr/bin").unwrap();
        assert_eq!(classify(&pyvenv).map(|k| k.id), Some("venv"));

        // terraform suffix rule
        let tf = root.join("infra/.terraform");
        fs::create_dir_all(&tf).unwrap();
        fs::write(root.join("infra/main.tf"), "terraform {}").unwrap();
        assert_eq!(classify(&tf).map(|k| k.id), Some("terraform"));

        // venv self marker without project files
        let venv = root.join(".venv");
        fs::create_dir_all(&venv).unwrap();
        fs::write(venv.join("pyvenv.cfg"), "home = /usr/bin").unwrap();
        assert_eq!(classify(&venv).map(|k| k.id), Some("venv"));

        // gradle build takes precedence over generic build
        let build = root.join("jvm/build");
        fs::create_dir_all(&build).unwrap();
        fs::write(root.join("jvm/build.gradle"), "").unwrap();
        assert_eq!(classify(&build).map(|k| k.id), Some("gradle-build"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn bare_name_rules_match_their_kinds() {
        let root = temp_fixture("bare");
        let cases = [
            ("node_modules", "node-modules"),
            (".next", "next"),
            (".nuxt", "nuxt"),
            (".svelte-kit", "svelte-kit"),
            (".turbo", "turbo"),
            (".parcel-cache", "parcel"),
            (".angular", "angular"),
            (".astro", "astro"),
            ("__pycache__", "pycache"),
            (".pytest_cache", "pytest"),
            (".mypy_cache", "mypy"),
            (".ruff_cache", "ruff"),
            (".tox", "tox"),
            (".nox", "nox"),
        ];
        for (name, expected) in cases {
            let dir = root.join(name);
            fs::create_dir_all(&dir).unwrap();
            assert_eq!(
                classify(&dir).map(|k| k.id),
                Some(expected),
                "rule for {name}"
            );
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn kondo_artifacts_are_covered() {
        let root = temp_fixture("kondo");

        let maven = root.join("maven/target");
        fs::create_dir_all(&maven).unwrap();
        fs::write(root.join("maven/pom.xml"), "").unwrap();
        assert_eq!(classify(&maven).map(|k| k.id), Some("maven-target"));

        let sbt_project = root.join("sbt/project/target");
        fs::create_dir_all(&sbt_project).unwrap();
        fs::write(root.join("sbt/build.sbt"), "").unwrap();
        assert_eq!(
            classify(&sbt_project).map(|k| k.id),
            Some("sbt-project-target")
        );

        let cargo_cache = root.join("cargo/.xwin-cache");
        fs::create_dir_all(&cargo_cache).unwrap();
        fs::write(root.join("cargo/Cargo.toml"), "").unwrap();
        assert_eq!(classify(&cargo_cache).map(|k| k.id), Some("xwin-cache"));

        let rn = root.join("rn");
        fs::create_dir_all(&rn).unwrap();
        fs::write(rn.join("package.json"), "{}").unwrap();
        let rn_build = rn.join("android/build");
        fs::create_dir_all(&rn_build).unwrap();
        assert_eq!(classify(&rn_build).map(|k| k.id), Some("android-build"));
        let derived = rn.join("ios/DerivedData");
        fs::create_dir_all(&derived).unwrap();
        assert_eq!(classify(&derived).map(|k| k.id), Some("ios-derived-data"));
        let pods = rn.join("ios/Pods");
        fs::create_dir_all(&pods).unwrap();
        assert_eq!(classify(&pods).map(|k| k.id), Some("pods"));
        let expo = rn.join(".expo");
        fs::create_dir_all(&expo).unwrap();
        assert_eq!(classify(&expo).map(|k| k.id), Some("expo"));

        let plain = root.join("plain");
        fs::create_dir_all(plain.join(".expo")).unwrap();
        fs::write(plain.join("package.json"), "{}").unwrap();
        assert!(classify(&plain.join(".expo")).is_none());

        let unity = root.join("unity");
        fs::create_dir_all(unity.join("Library")).unwrap();
        fs::write(unity.join("Assembly-CSharp.csproj"), "").unwrap();
        assert_eq!(
            classify(&unity.join("Library")).map(|k| k.id),
            Some("unity-library")
        );

        let unreal = root.join("unreal");
        fs::create_dir_all(unreal.join("Saved")).unwrap();
        fs::write(unreal.join("Game.uproject"), "{}").unwrap();
        assert_eq!(
            classify(&unreal.join("Saved")).map(|k| k.id),
            Some("unreal-saved")
        );

        let stack = root.join("stack/.stack-work");
        fs::create_dir_all(&stack).unwrap();
        fs::write(root.join("stack/stack.yaml"), "").unwrap();
        assert_eq!(classify(&stack).map(|k| k.id), Some("stack-work"));

        let cabal = root.join("cabal/dist-newstyle");
        fs::create_dir_all(&cabal).unwrap();
        fs::write(root.join("cabal/cabal.project"), "").unwrap();
        assert_eq!(classify(&cabal).map(|k| k.id), Some("cabal-dist"));

        let dotnet = root.join("dotnet/obj");
        fs::create_dir_all(&dotnet).unwrap();
        fs::write(root.join("dotnet/App.csproj"), "").unwrap();
        assert_eq!(classify(&dotnet).map(|k| k.id), Some("dotnet-obj"));

        let py = root.join("py");
        fs::create_dir_all(py.join("__pypackages__")).unwrap();
        fs::write(py.join("main.py"), "").unwrap();
        assert_eq!(
            classify(&py.join("__pypackages__")).map(|k| k.id),
            Some("pypackages")
        );

        let pixi = root.join("pixi/.pixi");
        fs::create_dir_all(&pixi).unwrap();
        fs::write(root.join("pixi/pixi.toml"), "").unwrap();
        assert_eq!(classify(&pixi).map(|k| k.id), Some("pixi"));

        let jup = root.join("jup/.ipynb_checkpoints");
        fs::create_dir_all(&jup).unwrap();
        fs::write(root.join("jup/a.ipynb"), "{}").unwrap();
        assert_eq!(classify(&jup).map(|k| k.id), Some("ipynb-checkpoints"));

        let flutter = root.join("flutter");
        fs::create_dir_all(flutter.join("build")).unwrap();
        fs::write(flutter.join("pubspec.yaml"), "").unwrap();
        assert_eq!(
            classify(&flutter.join("build")).map(|k| k.id),
            Some("flutter-build")
        );
        let ephemeral = flutter.join("linux/flutter/ephemeral");
        fs::create_dir_all(&ephemeral).unwrap();
        assert_eq!(
            classify(&ephemeral).map(|k| k.id),
            Some("flutter-ephemeral")
        );

        let elixir = root.join("elixir/_build");
        fs::create_dir_all(&elixir).unwrap();
        fs::write(root.join("elixir/mix.exs"), "").unwrap();
        assert_eq!(classify(&elixir).map(|k| k.id), Some("elixir-build"));

        let zig = root.join("zig/zig-out");
        fs::create_dir_all(&zig).unwrap();
        fs::write(root.join("zig/build.zig"), "").unwrap();
        assert_eq!(classify(&zig).map(|k| k.id), Some("zig-out"));

        let godot = root.join("godot/.godot");
        fs::create_dir_all(&godot).unwrap();
        fs::write(root.join("godot/project.godot"), "").unwrap();
        assert_eq!(classify(&godot).map(|k| k.id), Some("godot"));

        let swift = root.join("swift/.swiftpm");
        fs::create_dir_all(&swift).unwrap();
        fs::write(root.join("swift/Package.swift"), "").unwrap();
        assert_eq!(classify(&swift).map(|k| k.id), Some("swift-pm"));

        let cmake = root.join("cmake/build");
        fs::create_dir_all(&cmake).unwrap();
        fs::write(root.join("cmake/CMakeLists.txt"), "").unwrap();
        assert_eq!(classify(&cmake).map(|k| k.id), Some("cmake-build"));

        let cmake_prefix = root.join("cmake2/cmake-build-debug");
        fs::create_dir_all(&cmake_prefix).unwrap();
        fs::write(root.join("cmake2/CMakeLists.txt"), "").unwrap();
        assert_eq!(classify(&cmake_prefix).map(|k| k.id), Some("cmake"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn extra_mobile_python_and_cpp_artifacts_are_marker_gated() {
        let root = temp_fixture("extra");

        // Python egg-info suffix
        let egg = root.join("pyproj/pkg.egg-info");
        fs::create_dir_all(&egg).unwrap();
        assert_eq!(classify(&egg).map(|k| k.id), Some("egg-info"));

        // Flutter iOS CocoaPods symlinks and Pods
        let ios = root.join("flutter/ios");
        fs::create_dir_all(ios.join(".symlinks")).unwrap();
        fs::create_dir_all(ios.join("Pods")).unwrap();
        fs::write(ios.join("Podfile"), "").unwrap();
        assert_eq!(
            classify(&ios.join(".symlinks")).map(|k| k.id),
            Some("ios-symlinks")
        );
        assert_eq!(classify(&ios.join("Pods")).map(|k| k.id), Some("pods"));

        // Android NDK .cxx
        let android = root.join("app");
        fs::create_dir_all(android.join(".cxx")).unwrap();
        fs::write(android.join("build.gradle"), "").unwrap();
        assert_eq!(
            classify(&android.join(".cxx")).map(|k| k.id),
            Some("android-cxx")
        );

        // Xcode project dirs
        let xcode = root.join("xcode");
        fs::create_dir_all(xcode.join("DerivedData")).unwrap();
        fs::create_dir_all(xcode.join("build")).unwrap();
        fs::write(xcode.join("App.xcodeproj"), "").unwrap();
        assert_eq!(
            classify(&xcode.join("DerivedData")).map(|k| k.id),
            Some("xcode-derived-data")
        );
        assert_eq!(
            classify(&xcode.join("build")).map(|k| k.id),
            Some("xcode-build")
        );
        let no_xcode = root.join("plain2");
        fs::create_dir_all(no_xcode.join("DerivedData")).unwrap();
        assert!(classify(&no_xcode.join("DerivedData")).is_none());

        // CMake out/ and build-* variants
        let cmake = root.join("cmake-extra");
        fs::create_dir_all(cmake.join("out")).unwrap();
        fs::create_dir_all(cmake.join("build-debug")).unwrap();
        fs::write(cmake.join("CMakeLists.txt"), "").unwrap();
        assert_eq!(
            classify(&cmake.join("out")).map(|k| k.id),
            Some("cmake-out")
        );
        assert_eq!(
            classify(&cmake.join("build-debug")).map(|k| k.id),
            Some("cmake-build-variant")
        );
        let no_cmake = root.join("plain3");
        fs::create_dir_all(no_cmake.join("out")).unwrap();
        assert!(classify(&no_cmake.join("out")).is_none());

        // clangd cache inside project .cache/
        let clangd = cmake.join(".cache/clangd");
        fs::create_dir_all(&clangd).unwrap();
        assert_eq!(classify(&clangd).map(|k| k.id), Some("clangd-cache"));
        let stray_clangd = root.join("stray/.cache/clangd");
        fs::create_dir_all(&stray_clangd).unwrap();
        assert!(classify(&stray_clangd).is_none());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn kind_query_matches_id_label_and_category() {
        assert!(NODE_MODULES.matches_query("node"));
        assert!(NODE_MODULES.matches_query("Node"));
        assert!(RUST_TARGET.matches_query("rust-target"));
        assert!(!RUST_TARGET.matches_query("python"));
        let kinds = all_kinds();
        for rule in RULES {
            assert!(kinds.iter().any(|k| k.id == rule.kind.id));
        }
    }
}
