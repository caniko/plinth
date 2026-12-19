{
  description = "Plinth - personal website with Dioxus SSR";

  inputs = {
    # Rev-pinned: nix-cache-pin (cache-pin.pins.dioxus) owns this revision and
    # rewrites it via `nix run .#cache-pin-update`. Never point it at a branch
    # or `nix flake update` could drift past the dioxus-cli version gate.
    nixpkgs.url = "github:NixOS/nixpkgs/c8f90650c15282fa8656a041bfbbd2403997a9a7";

    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };

    # Multi-system consumers (nix-article, tzu, etc.) evaluate aarch64
    # outputs; nix-cache-pin's module only ships x86_64-linux binaries.
    nix-cache-pin = {
      url = "github:caniko/nix-cache-pin/trunk";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-parts.follows = "flake-parts";
      inputs.crane.follows = "crane";
      inputs.harbor-rs.follows = "harbor-rs";
    };

    crane.url = "github:ipetkov/crane";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    harbor-rs = {
      url = "github:caniko/harbor-rs/d43ae828e6c33744f744b1d84df8e632c6cee4a9";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-parts.follows = "flake-parts";
      inputs.crane.follows = "crane";
      inputs.rust-overlay.follows = "rust-overlay";
    };
  };

  outputs = inputs: let
    inherit (inputs) nixpkgs;
    topPkgs = import nixpkgs {
      system = "x86_64-linux";
      overlays = [(import inputs.rust-overlay)];
    };
    topProjectSiteLib = import ./nix/project-site.nix {
      pkgs = topPkgs;
      inherit (nixpkgs) lib;
    };
    topSiteChecksLib = import ./nix/site-checks.nix {
      pkgs = topPkgs;
      inherit (nixpkgs) lib;
    };
    topVisualAuditLib = import ./nix/visual-audit.nix {
      pkgs = topPkgs;
      inherit (nixpkgs) lib;
    };
    topPlinthProjects = topProjectSiteLib.mkProjectRegistry {
      plinth = topProjectSiteLib.mkProjectDefinition {
        id = "plinth";
        pname = "plinth-site";
        title = "Plinth";
        description = "A self-hosted personal website platform built with Dioxus, Postgres, semantic search, and Nix.";
        domain = "plinth.tartanoglu.com";
        configPath = ./website/plinth-project.toml;
        staticPaths = [
          {
            source = ./logo/plinth-logo.svg;
            target = "logo/plinth-logo.svg";
          }
        ];
        sourceUrl = "https://codeberg.org/caniko/plinth";
        appendStandardFooterLinks = true;
        portfolioDate = "2026-06-07T00:00:00Z";
        techStack = ["Rust" "Dioxus" "Postgres" "Nix"];
      };
    };
    topProjectReferences = nixpkgs.lib.mapAttrs (_: topProjectSiteLib.projectReferenceFromDefinition) topPlinthProjects;
    topPortfolioManifests = nixpkgs.lib.mapAttrs (_: topProjectSiteLib.portfolioManifestFromDefinition) topPlinthProjects;

    # Read the checked-in producer output.  Evaluation must not invoke Pkl or
    # import a derivation; generated-data-check below verifies freshness.
    portfolioFromPkl = import ./website/portfolio.generated.nix;
    portfolioItems = portfolioFromPkl.portfolio or [];

    # Reusable lib attr for both top-level and per-system exposure
    plinthLib =
      topProjectSiteLib
      // {
        plinthProjects = topPlinthProjects;
        projectReferences = topProjectReferences;
        portfolioManifests = topPortfolioManifests;
        siteChecks = topSiteChecksLib;
        visualAudit = topVisualAuditLib;
        inherit portfolioFromPkl portfolioItems;
      };

    # Build versions have one producer each:
    #   rust-toolchain.toml -> Rust channel/components/targets
    #   Cargo.lock -> Dioxus and wasm-bindgen versions
    #   harbor-rs -> compiler-cache policy and sccache client
    # Keep the Nix builders derived from those producers so local Cargo,
    # native Nix, Dioxus, and Crossbow cannot silently drift apart.
    cargoLockSpec = builtins.fromTOML (builtins.readFile ./Cargo.lock);
    cargoPackageVersion = name: let
      matches = nixpkgs.lib.filter (package: package.name == name) cargoLockSpec.package;
    in
      if matches == []
      then throw "Cargo.lock has no package named ${name}"
      else (builtins.head matches).version;
    dioxusVersion = cargoPackageVersion "dioxus";
    wasmBindgenVersion = cargoPackageVersion "wasm-bindgen";
    rustToolchainConfig = (builtins.fromTOML (builtins.readFile ./rust-toolchain.toml)).toolchain;
    rustChannel = rustToolchainConfig.channel;
    rustDate = nixpkgs.lib.concatStringsSep "-" (builtins.tail (nixpkgs.lib.splitString "-" rustChannel));

    # Nixpkgs 26.11 dropped x86_64-darwin; harbor-rs and nix-pklx ship
    # linux binaries only. aarch64-darwin keeps working through per-system
    # fallbacks (nixpkgs sccache/pkl) so consumers can still evaluate it.
    systems = ["x86_64-linux" "aarch64-linux" "aarch64-darwin"];
  in
    inputs.flake-parts.lib.mkFlake {inherit inputs;} (_: let
      mkPerSystem = {
        system,
        extraInputs ? {},
      }: let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [(import inputs.rust-overlay)];
        };

        inherit (pkgs) lib;

        wasm-bindgen-cli = pkgs.buildWasmBindgenCli {
          version = wasmBindgenVersion;
          src = pkgs.fetchCrate {
            pname = "wasm-bindgen-cli";
            version = wasmBindgenVersion;
            hash = "sha256-H6Is3fiZVxZCfOMWK5dWMSrtn50VGv0sfdnsT+cTtyk=";
          };
          cargoDeps = pkgs.rustPlatform.fetchCargoVendor {
            name = "wasm-bindgen-cli-${wasmBindgenVersion}-vendor";
            src = pkgs.fetchCrate {
              pname = "wasm-bindgen-cli";
              version = wasmBindgenVersion;
              hash = "sha256-H6Is3fiZVxZCfOMWK5dWMSrtn50VGv0sfdnsT+cTtyk=";
            };
            hash = "sha256-VucqkXbCi4qtQzY/HrXiDnbSURsagPsdNVMn1Tw3UiY=";
          };
        };

        dioxusCliContractAssertion =
          lib.assertMsg
          (pkgs.dioxus-cli.version == dioxusVersion)
          "Dioxus CLI drift: Cargo.lock requires ${dioxusVersion}, nixpkgs provides ${pkgs.dioxus-cli.version}";

        # harbor-rs owns the compiler-cache executable, wrapper, namespace,
        # and sandbox admission policy.  The product only selects the shared
        # fleet namespace; Atlas supplies the writable mount at build time.
        # harbor-rs ships binaries for a subset of systems (x86_64-linux,
        # aarch64-linux); other systems fall back to the nixpkgs sccache so
        # the flake can still evaluate (same pattern as nix-article).
        sccachePackage =
          if builtins.hasAttr system inputs.harbor-rs.packages
          then inputs.harbor-rs.packages.${system}.sccache
          else pkgs.sccache;
        buildCache = inputs.harbor-rs.lib.mkBuildCachePolicy {
          inherit pkgs sccachePackage;
          buildPackageSet = pkgs.buildPackages;
          namespaceScope = "canix-rust";
          namespaceGeneration = 5;
          # Hosts without a managed transport (GitHub Actions, containers)
          # use a private build-scoped dir instead of failing. Atlas still
          # prefers Redis and the host mount, which precede this branch.
          ephemeralFallback = true;
        };

        toolchain = inputs.harbor-rs.lib.mkToolchain {
          inherit pkgs;
          toolchainFile = ./rust-toolchain.toml;
        };
        inherit (toolchain) rustToolchain;
        inherit (toolchain) craneLib;
        canonicalNativeRustFlags = lib.concatStringsSep " " (lib.filter (flag: flag != "") [
          (lib.optionalString pkgs.stdenv.hostPlatform.isLinux "-C link-arg=-fuse-ld=mold")
          "-Zshare-generics=y"
        ]);
        canonicalNativeLinkerConfig = let
          target = pkgs.stdenv.hostPlatform.rust.rustcTarget;
          targetUpper = lib.toUpper (lib.replaceStrings ["-"] ["_"] target);
        in
          {
            "CARGO_TARGET_${targetUpper}_RUSTFLAGS" = canonicalNativeRustFlags;
          }
          // lib.optionalAttrs pkgs.stdenv.hostPlatform.isLinux {
            "CARGO_TARGET_${targetUpper}_LINKER" = "${pkgs.clang}/bin/clang";
          };

        cross = inputs.harbor-rs.lib.mkCross {
          inherit pkgs system;
          enableOsxcross = false;
        };
        # nix-pklx ships linux binaries only; other systems fall back to the
        # nixpkgs pkl so the flake can still evaluate (same pattern as the
        # harbor-rs sccache above).
        pklx =
          if builtins.hasAttr system (extraInputs.nix-pklx.packages or {})
          then extraInputs.nix-pklx.packages.${system}.pklx
          else pkgs.pkl;
        postgresqlWithPgvector = pkgs.buildPackages.postgresql_17.withPackages (ps: [ps.pgvector]);

        # Parameterized build function for configurability
        buildPlinth = {
          profile ? "prod",
          enableMold ? pkgs.stdenv.hostPlatform.isLinux,
          extraRustFlags ? "",
        }: let
          # Profile-specific settings
          profileSettings =
            if profile == "dev"
            then {
              cargoProfile = "dev";
              dioxusEnv = "DEV";
              rustOptLevel = "0";
            }
            else if profile == "minimal"
            then {
              cargoProfile = "release";
              dioxusEnv = "PROD";
              rustOptLevel = "z"; # Optimize for size
            }
            else {
              # prod profile (default)
              cargoProfile = "release";
              dioxusEnv = "PROD";
              rustOptLevel = "3";
            };

          # Build RUSTFLAGS based on configuration
          rustFlags = lib.concatStringsSep " " (
            lib.filter (s: s != "") [
              (lib.optionalString enableMold "-C link-arg=-fuse-ld=mold")
              "-Zshare-generics=y"
              extraRustFlags
            ]
          );

          # Cargo profile flag for build command
          cargoProfileFlag =
            if profileSettings.cargoProfile == "dev"
            then ""
            else "--release";

          # Conditional linker configuration
          # Dynamically set linker for the current architecture
          rustTarget = pkgs.stdenv.hostPlatform.rust.rustcTarget;
          rustTargetUpper = lib.toUpper (lib.replaceStrings ["-"] ["_"] rustTarget);
          linkerEnvVar = "CARGO_TARGET_${rustTargetUpper}_LINKER";
          # Use target-specific RUSTFLAGS so mold flags don't leak to wasm32
          rustflagsEnvVar = "CARGO_TARGET_${rustTargetUpper}_RUSTFLAGS";
          linkerConfig =
            if pkgs.stdenv.hostPlatform.isLinux && enableMold
            then {
              ${linkerEnvVar} = "${pkgs.clang}/bin/clang";
              ${rustflagsEnvVar} = rustFlags;
            }
            else {
              ${rustflagsEnvVar} = lib.concatStringsSep " " (lib.filter (s: s != "") ["-Zshare-generics=y" extraRustFlags]);
            };
        in
          craneLib.buildPackage (commonArgs
            // linkerConfig
            // {
              pname = "plinth";
              cargoArtifacts =
                if profileSettings.cargoProfile == "dev"
                then cargoArtifactsDev
                else if profile == "minimal"
                then cargoArtifactsMinimal
                else cargoArtifactsRelease;

              # Build the Dioxus server and browser targets explicitly.  Keeping
              # these commands visible makes the WASM feature graph and the
              # wasm-bindgen ABI pin auditable in CI.
              buildPhaseCargoCommand = ''
                cargo build --locked --package plinth-web --bin plinth-web --no-default-features --features server,brick-blog,brick-portfolio,brick-todo,brick-activity ${cargoProfileFlag}
                cargo build --locked --package plinth-cli --bin plinth ${cargoProfileFlag}
                if [ "''${CRANE_BUILD_DEPS_ONLY:-0}" != "1" ]; then
                  cargo build --locked --package plinth-web --bin plinth-web --target wasm32-unknown-unknown --no-default-features --features web,brick-blog,brick-portfolio,brick-todo,brick-activity ${cargoProfileFlag}
                fi
              '';

              # Tests run in the dedicated plinth-test check, which starts
              # Postgres for SQLx integration tests.
              doCheck = false;

              doNotPostBuildInstallCargoBinaries = true;

              # Set optimization level for WASM
              ${
                if profileSettings.cargoProfile == "dev"
                then "CARGO_PROFILE_DEV_OPT_LEVEL"
                else "CARGO_PROFILE_RELEASE_OPT_LEVEL"
              } =
                profileSettings.rustOptLevel;
              DIOXUS_ENV = profileSettings.dioxusEnv;

              # Install the server binary and site assets with wrapper script
              installPhase = ''
                if [ "${profileSettings.cargoProfile}" = "dev" ]; then
                  binaryPathForInstall="target/debug/plinth-web"
                else
                  binaryPathForInstall="target/release/plinth-web"
                fi
                dependencyOutput=0
                case "$(basename "$out")" in
                  *-deps|*-deps-*) dependencyOutput=1 ;;
                esac
                if [ "''${CRANE_BUILD_DEPS_ONLY:-0}" = "1" ] || { [ "$dependencyOutput" = "1" ] && [ ! -f "$binaryPathForInstall" ]; }; then
                  # Dependency-only artifacts need only an output directory;
                  # dummy sources do not produce final binaries or site assets.
                  mkdir -p $out
                else
                if [ ! -f "$binaryPathForInstall" ]; then
                  echo "missing Plinth server binary: $binaryPathForInstall" >&2
                  exit 1
                fi
                mkdir -p $out/bin
                mkdir -p $out/site

                # Copy server binary
                ${linkDioxusAssets profileSettings.cargoProfile}

                # Copy CLI binary
                if [ "${profileSettings.cargoProfile}" = "dev" ]; then
                  cliBinaryPath="target/debug/plinth"
                else
                  cliBinaryPath="target/release/plinth"
                fi
                cp $cliBinaryPath $out/bin/plinth

                # Create the compatibility service name used by existing NixOS
                # modules while the executable itself is now Dioxus-owned.
                cat > $out/bin/plinth-server <<EOF
                #!/bin/sh
                export DIOXUS_PUBLIC_PATH="\''${DIOXUS_PUBLIC_PATH:-$out/site}"
                if [ -z "\''${PLINTH_RENDER_CACHE_DIR:-}" ] && [ -n "\''${STATE_DIRECTORY:-}" ]; then
                  # Namespace rendered HTML by the package profile. A
                  # deployment may override this with a revision-specific
                  # path through PLINTH_RENDER_CACHE_DIR.
                  export PLINTH_RENDER_CACHE_DIR="\''${STATE_DIRECTORY}/render-cache/plinth-${profileSettings.cargoProfile}"
                fi
                exec $out/bin/plinth-server-unwrapped "\$@"
                EOF
                chmod +x $out/bin/plinth-server

                # Package browser output only for the final package. Crane's
                # dependency-only derivation also runs buildPhaseCargoCommand,
                # but replaces workspace crates with dummy sources; running
                # wasm-bindgen there fails while probing dummy intrinsics.
                mkdir -p target/site/pkg
                wasm-bindgen target/wasm32-unknown-unknown/${
                  if profileSettings.cargoProfile == "dev"
                  then "debug"
                  else "release"
                }/plinth-web.wasm --target web --out-dir target/site/pkg --out-name plinth
                tailwindcss --input input.css --output target/site/plinth.css --minify
                cp -r public/* target/site/
                ${stampSiteAssets "target/site"}

                # Copy site assets (WASM, JS, CSS, and public files).
                cp -r target/site/* $out/site/

                # Install example configuration
                mkdir -p $out/share/plinth
                if [ -f plinth.toml ]; then
                  cp plinth.toml $out/share/plinth/plinth.toml
                fi
                fi
              '';
            });

        # When filtering sources, include all files needed for Dioxus + Tailwind.
        unfilteredRoot = ./.; # The original, unfiltered source
        src = lib.fileset.toSource {
          root = unfilteredRoot;
          fileset = lib.fileset.unions [
            # Default files from crane (Rust and cargo files)
            (craneLib.fileset.commonCargoSources unfilteredRoot)
            # Workspace members
            (lib.fileset.maybeMissing ./crates/client)
            (lib.fileset.maybeMissing ./crates/dioxus-ui)
            (lib.fileset.maybeMissing ./crates/server)
            (lib.fileset.maybeMissing ./crates/shared)
            (lib.fileset.maybeMissing ./crates/cli)
            (lib.fileset.maybeMissing ./crates/forge)
            (lib.fileset.maybeMissing ./crates/person)
            (lib.fileset.maybeMissing ./crates/project)
            (lib.fileset.maybeMissing ./crates/pcomfy)
            (lib.fileset.maybeMissing ./crates/progress)
            # Company fixtures read by plinth-project tests
            (lib.fileset.maybeMissing ./website/company-examples)
            # Tailwind configuration
            (lib.fileset.fileFilter (
                file:
                  lib.any file.hasExt [
                    "js" # tailwind.config.js
                    "css" # input.css
                  ]
              )
              unfilteredRoot)
            # Public assets directory
            (lib.fileset.maybeMissing ./public)
            (lib.fileset.maybeMissing ./Dioxus.toml)
            # Static CSR shell
            (lib.fileset.maybeMissing ./csr)
            # Default configuration file
            (lib.fileset.maybeMissing ./plinth.toml)
            # Canonical local toolchain contract
            (lib.fileset.maybeMissing ./rust-toolchain.toml)
            # Development helper scripts used by Nix checks
            (lib.fileset.maybeMissing ./scripts)
          ];
        };

        # Common arguments for all builds
        commonArgs =
          {
            inherit src;
            strictDeps = true;
            # The wrapper and environment come from harbor-rs.  This keeps
            # dependency builds and final packages on the same cache contract.
            inherit (buildCache.rustEnv) RUSTC_WRAPPER CARGO_INCREMENTAL;

            buildInputs =
              [
                pkgs.openssl
                pkgs.onnxruntime
              ]
              ++ lib.optionals pkgs.stdenv.hostPlatform.isDarwin [
                # Additional darwin specific inputs can be set here
                pkgs.libiconv
              ];

            nativeBuildInputs =
              [
                # Dioxus CLI is used for local fullstack routing and asset checks;
                # release builds still use the explicit commands above.
                pkgs.dioxus-cli
                # Patches Dioxus `asset!` manifests into raw-cargo binaries.
                (inputs.harbor-rs.lib.mkDioxusAssetLinker {
                  inherit pkgs;
                  dioxusCli = pkgs.dioxus-cli;
                })
                # Tailwind CSS standalone binary (v4 with native @plugin support)
                pkgs.tailwindcss_4
                # wasm-bindgen-cli version must match Cargo.lock
                wasm-bindgen-cli
                # libclang needed by bindgen-based dependencies
                pkgs.llvmPackages.libclang.lib
                # pkg-config needed by openssl-sys
                pkgs.pkg-config
                # wasm-opt for optimizing WASM output
                pkgs.binaryen
                # Compiler-object cache wrapper supplied by harbor-rs. Atlas
                # supplies SCCACHE_DIR through the Nix daemon; local builds use
                # the wrapper's sandbox fallback.
                buildCache.wrapper
              ]
              ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [
                # Mold linker for faster linking on Linux
                pkgs.mold
                pkgs.clang
              ];

            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            # Tell ort-sys to use the system ONNX Runtime instead of downloading
            ORT_LIB_LOCATION = "${pkgs.onnxruntime}/lib";
            ORT_PREFER_DYNAMIC_LINK = "1";

            # Keep the dependency artifact under the same target-specific flags
            # used by native package/check derivations. Cargo fingerprints these
            # flags, so applying them after buildDepsOnly defeats reuse.
          }
          // canonicalNativeLinkerConfig;

        # Every build serves the same /plinth.css and /pkg/plinth.js names, and
        # Nix store files all carry the epoch mtime, so a CDN or browser that
        # revalidates an old copy gets 304 and pairs new HTML with stale CSS
        # and JS. Stamp each referenced file's content hash into index.html so
        # a changed file is always a new URL.
        stampSiteAssets = dir: ''
          for asset in plinth.css pkg/plinth.js pkg/plinth_bg.wasm; do
            grep -qF "\"/$asset\"" "${dir}/index.html" || continue
            hash=$(sha256sum "${dir}/$asset" | cut -c1-16)
            sed -i "s|\"/$asset\"|\"/$asset?v=$hash\"|g" "${dir}/index.html"
          done
        '';

        # Plain `cargo` builds never link Dioxus `asset!` data, so both the
        # server binary and the browser bundle keep the dx placeholder
        # stylesheet URL. Patch a writable copy of each with the pinned CLI;
        # the wasm must be patched before wasm-bindgen consumes it. Fail when
        # the Tartan stylesheet did not materialise.
        linkDioxusAssets = cargoProfile: ''
          mkdir -p target/site/assets
          dioxus-link-assets "target/wasm32-unknown-unknown/${
            if cargoProfile == "dev"
            then "debug"
            else cargoProfile
          }/plinth-web.wasm" target/site/assets
          cp "$binaryPathForInstall" target/plinth-server-linked
          dioxus-link-assets target/plinth-server-linked target/site/assets
          cp target/plinth-server-linked "$out/bin/plinth-server-unwrapped"
          if ! ls target/site/assets/tartan-ui-*.css >/dev/null 2>&1; then
            echo "dioxus asset linking produced no tartan-ui stylesheet" >&2
            exit 1
          fi
        '';

        crossPlinthArgs =
          commonArgs
          // {
            buildPhaseCargoCommand = ''
              cargo build --locked --package plinth-web --bin plinth-web --no-default-features --features server,brick-blog,brick-portfolio,brick-todo,brick-activity --release
              cargo build --locked --package plinth-cli --bin plinth --release
              if [ "''${CRANE_BUILD_DEPS_ONLY:-0}" != "1" ]; then
                cargo build --locked --package plinth-web --bin plinth-web --target wasm32-unknown-unknown --no-default-features --features web,brick-blog,brick-portfolio,brick-todo,brick-activity --release
              fi
            '';
            doCheck = false;
            doNotPostBuildInstallCargoBinaries = true;
            CARGO_PROFILE_RELEASE_OPT_LEVEL = "3";
            DIOXUS_ENV = "PROD";
            CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-Zshare-generics=y";
            installPhase = ''
              binaryPathForInstall="target/release/plinth-web"
              cliBinaryPath="target/release/plinth"
              # Cross Cargo builds place host binaries under a target-qualified
              # directory (for example target/aarch64-unknown-linux-gnu/release).
              # Keep native output unchanged, but discover the qualified output
              # before failing the install phase.
              if [ ! -f "$binaryPathForInstall" ]; then
                for candidate in target/*/release/plinth-web; do
                  if [ -f "$candidate" ]; then
                    binaryPathForInstall="$candidate"
                    cliBinaryPath="$(dirname "$candidate")/plinth"
                    break
                  fi
                done
              fi
              dependencyOutput=0
              case "$(basename "$out")" in
                *-deps|*-deps-*) dependencyOutput=1 ;;
              esac
              if [ "''${CRANE_BUILD_DEPS_ONLY:-0}" = "1" ] || { [ "$dependencyOutput" = "1" ] && [ ! -f "$binaryPathForInstall" ]; }; then
                mkdir -p $out
              else
              if [ ! -f "$binaryPathForInstall" ]; then
                echo "missing Plinth server binary: $binaryPathForInstall" >&2
                exit 1
              fi
              mkdir -p $out/bin
              mkdir -p $out/site
              ${linkDioxusAssets "release"}
              cp "$cliBinaryPath" $out/bin/plinth
              cat > $out/bin/plinth-server <<EOF
              #!/bin/sh
              export DIOXUS_PUBLIC_PATH="\''${DIOXUS_PUBLIC_PATH:-$out/site}"
              if [ -z "\''${PLINTH_RENDER_CACHE_DIR:-}" ] && [ -n "\''${STATE_DIRECTORY:-}" ]; then
                # Namespace rendered HTML by the package profile. A deployment
                # may override this with a revision-specific path.
                export PLINTH_RENDER_CACHE_DIR="\''${STATE_DIRECTORY}/render-cache/plinth-release"
              fi
              exec $out/bin/plinth-server-unwrapped "\$@"
              EOF
              chmod +x $out/bin/plinth-server

              # Crane's dependency-only derivation also runs
              # buildPhaseCargoCommand with dummy workspace sources. Keep
              # wasm-bindgen and site packaging in installPhase so it only runs
              # for the final package, where the real WASM artifact exists.
              mkdir -p target/site/pkg
              wasm-bindgen target/wasm32-unknown-unknown/release/plinth-web.wasm --target web --out-dir target/site/pkg --out-name plinth
              tailwindcss --input input.css --output target/site/plinth.css --minify
              cp -r public/* target/site/
              ${stampSiteAssets "target/site"}

              cp -r target/site/* $out/site/
              mkdir -p $out/share/plinth
              if [ -f plinth.toml ]; then
                cp plinth.toml $out/share/plinth/plinth.toml
              fi
              fi
            '';
          };
        crossPackageSet = inputs.harbor-rs.lib.mkCrossPackages ({
            inherit pkgs craneLib cross;
            pname = "plinth";
            commonArgs = crossPlinthArgs;
            targets = ["native" "aarch64-linux"];
            targetArgs."aarch64-linux" = let
              # Target libraries retain their native nixpkgs identity so a
              # consumer can substitute them instead of starting a C++ cross build.
              onnxruntime = nixpkgs.legacyPackages.aarch64-linux.onnxruntime;
              buildPrefix = pkgs.stdenv.buildPlatform.rust.cargoEnvVarTarget;
            in {
              buildInputs = [cross.linuxAarch64.pkgsCross.openssl onnxruntime];
              ORT_LIB_LOCATION = "${onnxruntime}/lib";
              # ort-sys uses TLS in a build script. Its OpenSSL must match the
              # build machine, while target crates keep using target pkg-config.
              "${buildPrefix}_OPENSSL_LIB_DIR" = "${lib.getLib pkgs.openssl}/lib";
              "${buildPrefix}_OPENSSL_INCLUDE_DIR" = "${lib.getDev pkgs.openssl}/include";
            };
          }
          // lib.optionalAttrs (builtins.hasAttr "toolchainArgs" (builtins.functionArgs inputs.harbor-rs.lib.mkCrossPackages)) {
            toolchainArgs = {
              channel = lib.head (lib.splitString "-" rustChannel);
              date = rustDate;
              extensions = rustToolchainConfig.components;
              crossTargets = rustToolchainConfig.targets;
            };
          });

        # Linker configuration for cargo test and other non-build checks uses
        # the same target-specific flags as buildDepsOnly.
        baseLinkerConfig = canonicalNativeLinkerConfig;

        # Build each Cargo compilation class against matching dependency
        # artifacts. Sharing a release deps derivation with a debug or
        # size-optimized build changes Cargo's profile fingerprints and
        # causes the entire dependency graph to compile again under a
        # different key.
        cargoArtifactsFor = {
          profile,
          optLevel,
        }:
          craneLib.buildDepsOnly (commonArgs
            // {
              pname = "plinth-${profile}-deps";
              ${
                if profile == "dev"
                then "CARGO_PROFILE"
                else "CARGO_PROFILE_RELEASE_OPT_LEVEL"
              } =
                if profile == "dev"
                then profile
                else optLevel;
            });
        cargoArtifactsRelease = cargoArtifactsFor {
          profile = "release";
          optLevel = "3";
        };
        cargoArtifactsMinimal = cargoArtifactsFor {
          profile = "minimal";
          optLevel = "z";
        };
        cargoArtifactsDev = cargoArtifactsFor {
          profile = "dev";
          optLevel = "0";
        };
        # All release checks and single-binary packages use this canonical
        # release class; profile-specific bundles select their own above.
        cargoArtifacts = cargoArtifactsRelease;

        # plinth-desktop pins Dioxus 0.8 in its own workspace and lockfile, so
        # the root workspace gates never compile it; it gets its own checks.
        desktopArgs = {
          pname = "plinth-desktop";
          version = "0.1.0";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              # Root and path-dependency manifests for workspace inheritance.
              (craneLib.fileset.commonCargoSources ./.)
              ./crates/desktop
            ];
          };
          cargoLock = ./crates/desktop/Cargo.lock;
          cargoToml = ./crates/desktop/Cargo.toml;
          postUnpack = ''
            cd $sourceRoot/crates/desktop
            sourceRoot=.
          '';
          strictDeps = true;
          inherit (buildCache.rustEnv) RUSTC_WRAPPER CARGO_INCREMENTAL;
          nativeBuildInputs = [buildCache.wrapper];
        };
        desktopArtifacts = craneLib.buildDepsOnly desktopArgs;

        # Canonical Dioxus fullstack bundle. harbor-rs owns the offline
        # Dioxus/Cargo/WASM mechanics; Plinth keeps its Tailwind pipeline and
        # runtime inputs in this product flake.
        plinth-dioxus-helper = inputs.harbor-rs.lib.mkDioxusFullstackPackage ({
            inherit pkgs src craneLib;
            cargoLock = ./Cargo.lock;
            pname = "plinth-dioxus-helper";
            package = "plinth-web";
            binary = "plinth-web";
            serverInstallName = "plinth-server";
            serverBinary = "server";
            wrapServer = false;
            inherit rustToolchain;
            inherit wasm-bindgen-cli;
            profile = "release";
            debugSymbols = false;
            noDefaultFeatures = true;
            webFeatures = ["web" "brick-blog" "brick-portfolio" "brick-todo" "brick-activity"];
            serverFeatures = ["server" "brick-blog" "brick-portfolio" "brick-todo" "brick-activity"];
            publicSubdir = "site";
            strictDeps = true;
            inherit buildCache;
            inherit (commonArgs) buildInputs;
            nativeBuildInputs = [pkgs.tailwindcss_4];
            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            ORT_LIB_LOCATION = "${pkgs.onnxruntime}/lib";
            ORT_PREFER_DYNAMIC_LINK = "1";
            CARGO_PROFILE_RELEASE_OPT_LEVEL = "3";
            DIOXUS_ENV = "PROD";
            postBuild = ''
              tailwindcss --input input.css --output "$TMPDIR/dioxus-out/public/plinth.css" --minify
              ${stampSiteAssets "$TMPDIR/dioxus-out/public"}
            '';
            postInstall = ''
              mv "$out/bin/plinth-server" "$out/bin/plinth-server-unwrapped"
              cat > "$out/bin/plinth-server" <<EOF
              #!/bin/sh
              export DIOXUS_PUBLIC_PATH="\''${DIOXUS_PUBLIC_PATH:-$out/site}"
              if [ -z "\''${PLINTH_RENDER_CACHE_DIR:-}" ] && [ -n "\''${STATE_DIRECTORY:-}" ]; then
                export PLINTH_RENDER_CACHE_DIR="\''${STATE_DIRECTORY}/render-cache/plinth-release"
              fi
              exec "$out/bin/plinth-server-unwrapped" "\$@"
              EOF
              chmod +x "$out/bin/plinth-server"
              mkdir -p "$out/share/plinth"
              if [ -f plinth.toml ]; then
                cp plinth.toml "$out/share/plinth/plinth.toml"
              fi
            '';
          }
          // canonicalNativeLinkerConfig);

        # Build variants using the parameterized function. Production now
        # composes the shared harbor-rs Dioxus bundle with the product CLI;
        # the legacy parameterized builder remains for dev/minimal rollback
        # profiles until their independent cutover canaries are complete.
        plinth = pkgs.symlinkJoin {
          name = "plinth";
          paths = [plinth-dioxus-helper plinth-cli];
        };
        plinth-dev = buildPlinth {profile = "dev";};
        plinth-minimal = buildPlinth {profile = "minimal";};

        plinth-csr = craneLib.buildPackage (commonArgs
          // {
            pname = "plinth-csr";
            inherit cargoArtifacts;

            buildPhaseCargoCommand = ''
              cargo build --locked --package plinth-web --bin plinth-web \
                --target wasm32-unknown-unknown \
                --no-default-features \
                --features web,brick-blog,brick-portfolio,brick-todo,brick-activity \
                --release
            '';

            doCheck = false;
            doNotPostBuildInstallCargoBinaries = true;

            installPhase = ''
              mkdir -p $out/pkg

              wasm-bindgen \
                target/wasm32-unknown-unknown/release/plinth-web.wasm \
                --target web \
                --out-dir $out/pkg \
                --out-name plinth

              tailwindcss \
                --input input.css \
                --output $out/plinth.css \
                --minify

              cp public/index.html $out/index.html
              cp -r public/* $out/
              ${stampSiteAssets "$out"}
            '';
          });

        plinth-cli = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "plinth-cli";
            cargoExtraArgs = "--locked --package plinth-cli --bin plinth";
            doCheck = false;
            postInstall = ''
              ln -s $out/bin/plinth $out/bin/plinth-cli
            '';
          });

        plinth-project = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "plinth-project";
            cargoExtraArgs = "--locked --package plinth-project --bin plinth-project";
            doCheck = false;
          });

        plinth-progress = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "plinth-progress";
            cargoExtraArgs = "--locked --package plinth-progress --bin plinth-progress";
            doCheck = false;
          });

        plinth-company = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "plinth-company";
            cargoExtraArgs = "--locked --package plinth-project --bin plinth-company --no-default-features --features brick-company,brick-hero,brick-feature-grid,brick-content,brick-workflow-steps,brick-trust-panel,brick-screenshot-grid,brick-blog,brick-widget,brick-nexus-highlights";
            doCheck = false;
          });

        plinth-person = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "plinth-person";
            cargoExtraArgs = "--locked --package plinth-person";
            doCheck = true;
          });

        pcomfy = craneLib.buildPackage (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            pname = "pcomfy";
            cargoExtraArgs = "--locked --package pcomfy --bin pcomfy";
            doCheck = false;
          });
        projectSiteLib = import ./nix/project-site.nix {
          inherit pkgs lib;
          plinthProject = plinth-project;
          plinthCompany = plinth-company;
        };
        progressPageLib = import ./nix/progress-page.nix {
          inherit pkgs lib;
          plinthProgress = plinth-progress;
        };
        progressExample = progressPageLib.mkProgressPage {
          src = ./crates/progress/examples/progress.toml;
          config = ./website/plinth-project.toml;
          version = "1.2.0";
        };
        visualAuditLib = import ./nix/visual-audit.nix {
          inherit pkgs lib;
        };

        # Documentation built with mdBook and published as the Codeberg Pages site.
        docs = pkgs.stdenv.mkDerivation {
          pname = "plinth-docs";
          version = "0.1.0";
          src = lib.fileset.toSource {
            root = unfilteredRoot;
            fileset = lib.fileset.maybeMissing ./docs;
          };
          nativeBuildInputs = [pkgs.mdbook];
          phases = ["buildPhase" "installPhase"];
          buildPhase = ''
            if [ -d "$src/docs" ]; then
              cp -r --no-preserve=mode "$src/docs" docs
            else
              cp -r --no-preserve=mode "$src" docs
            fi
            mdbook build docs
          '';
          installPhase = ''
            cp -r docs/book $out
          '';
        };

        plinthProjects = projectSiteLib.mkProjectRegistry {
          plinth = projectSiteLib.mkProjectDefinition {
            id = "plinth";
            pname = "plinth-site";
            title = "Plinth";
            description = "A self-hosted personal website platform built with Dioxus, Postgres, semantic search, and Nix.";
            domain = "plinth.tartanoglu.com";
            configPath = ./website/plinth-project.toml;
            staticPaths = [
              {
                source = ./logo/plinth-logo.svg;
                target = "logo/plinth-logo.svg";
              }
            ];
            docsPackage = docs;
            sourceUrl = "https://codeberg.org/caniko/plinth";
            appendStandardFooterLinks = true;
            portfolioDate = "2026-06-07T00:00:00Z";
            techStack = ["Rust" "Dioxus" "Postgres" "Nix"];
          };
        };

        projectReferences = lib.mapAttrs (_: projectSiteLib.projectReferenceFromDefinition) plinthProjects;
        portfolioManifests = lib.mapAttrs (_: projectSiteLib.portfolioManifestFromDefinition) plinthProjects;
        projectReferencesJson = pkgs.writeText "plinth-project-references.json" (builtins.toJSON projectReferences);
        # The Nix-facing registry is keyed by project id, while the CLI
        # contract consumes a JSON array of manifest objects.
        portfolioManifestsJson = pkgs.buildPackages.writeText "plinth-portfolio-manifests.json" (builtins.toJSON (lib.attrValues portfolioManifests));
        portfolioManifestFiles = lib.mapAttrs (_: projectSiteLib.portfolioManifestFileFromDefinition) plinthProjects;
        site = projectSiteLib.mkProjectSiteFromDefinition plinthProjects.plinth;
        website = site;
        mdbook = docs;

        companyExample = projectSiteLib.mkCompanySite {
          pname = "plinth-company-example";
          domain = "company.example";
          configPath = pkgs.writeText "plinth-company.toml" (lib.replaceStrings
            ["../../crates/project/src/company/InterVariable.woff2"]
            ["assets/custom.woff2"]
            (builtins.readFile ./website/company-examples/mixed.toml));
          staticPaths = [
            {
              source = ./website/company-examples/assets;
              target = "website/assets";
            }
            {
              source = ./crates/project/src/company/InterVariable.woff2;
              target = "website/assets/custom.woff2";
            }
          ];
        };

        websiteMarkers = pkgs.runCommand "plinth-website-markers" {} ''
          grep -q 'Plinth' ${website}/index.html
          grep -q 'href="/docs/"' ${website}/index.html
          grep -q 'From clone to local site' ${website}/index.html
          grep -q 'feature-card' ${website}/index.html
          grep -q 'workflow-steps' ${website}/index.html
          grep -q 'trust-panel' ${website}/index.html
          test -f ${website}/plinth-logo.svg
          touch $out
        '';

        siteChecksModuleMarkers = let
          target = {
            id = "example";
            title = "Example";
            url = "https://example.com";
            kind = "static";
            markers = ["Example"];
          };
          stubHomeOptions = {lib, ...}: {
            options = {
              home.packages = lib.mkOption {
                type = lib.types.listOf lib.types.package;
                default = [];
              };
              home.sessionVariables = lib.mkOption {
                type = lib.types.attrsOf lib.types.str;
                default = {};
              };
              xdg.configFile = lib.mkOption {
                type = lib.types.attrsOf (lib.types.submodule {
                  options.source = lib.mkOption {
                    type = lib.types.path;
                  };
                });
                default = {};
              };
              assertions = lib.mkOption {
                type = lib.types.listOf lib.types.attrs;
                default = [];
              };
            };
          };
          stubNixosOptions = {lib, ...}: {
            options = {
              environment.systemPackages = lib.mkOption {
                type = lib.types.listOf lib.types.package;
                default = [];
              };
              environment.sessionVariables = lib.mkOption {
                type = lib.types.attrsOf lib.types.str;
                default = {};
              };
              environment.etc = lib.mkOption {
                type = lib.types.attrsOf (lib.types.submodule {
                  options.source = lib.mkOption {
                    type = lib.types.path;
                  };
                });
                default = {};
              };
              assertions = lib.mkOption {
                type = lib.types.listOf lib.types.attrs;
                default = [];
              };
            };
          };
          homeEval = lib.evalModules {
            specialArgs = {inherit pkgs;};
            modules = [
              stubHomeOptions
              inputs.self.homeModules.site-checks
              {
                programs.plinth.siteChecks = {
                  enable = true;
                  package = plinth-cli;
                  targets = [target];
                };
              }
            ];
          };
          nixosEval = lib.evalModules {
            specialArgs = {inherit pkgs;};
            modules = [
              stubNixosOptions
              inputs.self.nixosModules.site-checks
              {
                services.plinth.siteChecks = {
                  enable = true;
                  package = plinth-cli;
                  targets = [target];
                };
              }
            ];
          };
          homeConfig = homeEval.config.xdg.configFile."plinth/site-checks.toml".source;
          nixosConfig = nixosEval.config.environment.etc."plinth/site-checks.toml".source;
        in
          pkgs.runCommand "plinth-site-checks-module-markers" {} ''
            grep -q 'id = "example"' ${homeConfig}
            grep -q 'kind = "static"' ${homeConfig}
            grep -q 'expected_status = 200' ${homeConfig}
            grep -q 'id = "example"' ${nixosConfig}
            grep -q 'kind = "static"' ${nixosConfig}
            grep -q 'expected_status = 200' ${nixosConfig}
            touch $out
          '';

        visualAuditPklFixture = builtins.fromJSON (builtins.readFile ./pkl/VisualAudit.fixture.json);
        visualAuditTargets = visualAuditLib.targetsFromPkl visualAuditPklFixture;
        visualAuditHelperMarkers = visualAuditLib.mkTargetsMarkerCheck {
          name = "plinth-visual-audit-helper-markers";
          targets = visualAuditTargets;
          expectedIds = ["project" "personal"];
        };

        # Broker-themed project sites must advertise the copied stylesheet to
        # both the HTTP site checker and the visual audit.
        brokerSiteMarkers = let
          def = {
            id = "broker";
            title = "Broker";
            domain = "broker.example";
            brokerCss = pkgs.writeText "theme.css" ":root{}";
          };
          siteChecksConfig = topSiteChecksLib.configFile "broker-site-checks.toml" [
            (topSiteChecksLib.projectTargetFromDefinition def)
          ];
          visualAuditConfig = visualAuditLib.configFile "broker-visual-audit.json" [
            (visualAuditLib.projectTargetFromDefinition def)
          ];
        in
          pkgs.runCommand "plinth-broker-site-markers" {} ''
            grep -q '/broker-theme.css' ${siteChecksConfig}
            grep -q '/broker-theme.css' ${visualAuditConfig}
            touch $out
          '';

        # Rustdoc API documentation
        rustdoc = craneLib.cargoDoc (commonArgs
          // baseLinkerConfig
          // {
            inherit cargoArtifacts;
            cargoDocExtraArgs = "--workspace --exclude plinth-client --no-deps";
          });

        # Combined output: mdBook docs + rustdoc API reference
        docs-full = pkgs.runCommand "plinth-docs-full" {} ''
          mkdir -p $out
          cp -r ${docs}/* $out/
          mkdir -p $out/api/rustdoc
          cp -r ${rustdoc}/share/doc/* $out/api/rustdoc/
        '';
      in
        assert dioxusCliContractAssertion; {
          lib =
            projectSiteLib
            // progressPageLib
            // {
              plinthProjects = topPlinthProjects;
              projectReferences = topProjectReferences;
              portfolioManifests = topPortfolioManifests;
              siteChecks = topSiteChecksLib;
              visualAudit = visualAuditLib;
              inherit (plinthLib) portfolioFromPkl;
              inherit (plinthLib) portfolioItems;
            };
          checks = {
            # Build the app as part of `nix flake check` for convenience
            inherit plinth plinth-csr;
            cross-onnx-runtime = let
              package = crossPackageSet."plinth-aarch64-linux";
              onnxruntime = nixpkgs.legacyPackages.aarch64-linux.onnxruntime;
              buildPrefix = pkgs.stdenv.buildPlatform.rust.cargoEnvVarTarget;
            in
              assert lib.assertMsg (
                system
                != "x86_64-linux"
                || lib.all (build:
                  build.ORT_LIB_LOCATION
                  == "${onnxruntime}/lib"
                  && builtins.elem (toString (lib.getDev onnxruntime)) (map toString build.buildInputs)
                  && builtins.elem (toString (lib.getDev cross.linuxAarch64.pkgsCross.openssl)) (map toString build.buildInputs)
                  && (build."${buildPrefix}_OPENSSL_LIB_DIR" or null) == "${lib.getLib pkgs.openssl}/lib"
                  && (build."${buildPrefix}_OPENSSL_INCLUDE_DIR" or null) == "${lib.getDev pkgs.openssl}/include"
                  && !(build ? OPENSSL_LIB_DIR || build ? OPENSSL_INCLUDE_DIR)) [package package.cargoArtifacts]
              ) "Plinth ARM dependency and final builds must separate build-native OpenSSL from target OpenSSL and ONNX Runtime";
                pkgs.runCommand "plinth-cross-onnx-runtime" {} "touch $out";
            plinth-company-site = pkgs.runCommand "plinth-company-site-check" {} ''
              test -x ${plinth-company}/bin/plinth-company
              test -s ${companyExample}/images/portrait.svg
              test -s ${companyExample}/images/logo.svg
              test -s ${companyExample}/fonts/field.woff2
              grep -q 'class="company-portrait"' ${companyExample}/index.html
              grep -q 'data-lightbox-image=' ${companyExample}/index.html
              grep -q 'content="plinth-company"' ${companyExample}/index.html
              grep -qx 'company.example' ${companyExample}/.domains
              touch $out
            '';

            plinth-progress-example = pkgs.runCommand "plinth-progress-example-check" {page = progressExample;} ''
              test -f "$page/index.html"
              test "$(find "$page" -type f | wc -l)" -eq 1
              grep -q 'noindex' "$page/index.html"
              grep -q 'Content-Security-Policy' "$page/index.html"
              grep -q '#FAFAF7' "$page/index.html"
              # `! grep` would not trip errexit, so fail explicitly.
              if grep -Eq '<script|<link|<img|src=|url\(|@import' "$page/index.html"; then exit 1; fi
              touch "$out"
            '';
            plinth-progress-guard-missing = let
              failed = pkgs.testers.testBuildFailure (progressPageLib.mkProgressPage {
                src = ./crates/progress/examples/progress.toml;
                version = "9.9.9";
              });
            in
              pkgs.runCommand "plinth-progress-guard-missing-check" {inherit failed;} ''
                grep -q 'version "9.9.9" not found' "$failed/testBuildFailure.log"
                test "$(cat "$failed/testBuildFailure.exit")" = 1
                touch "$out"
              '';
            plinth-progress-no-config =
              pkgs.runCommand "plinth-progress-no-config-check" {
                page = progressPageLib.mkProgressPage {
                  src = ./crates/progress/examples/progress.toml;
                  config = null;
                  version = null;
                };
              } ''
                test -f "$page/index.html"
                test "$(find "$page" -type f | wc -l)" -eq 1
                grep -q 'noindex' "$page/index.html"
                grep -q 'Content-Security-Policy' "$page/index.html"
                grep -q 'var(--pp-paper, #0d1117)' "$page/index.html"
                if grep -Eq '<script|<link|<img|src=|url\(|@import' "$page/index.html"; then exit 1; fi
                touch "$out"
              '';

            generated-data-check =
              pkgs.runCommand "plinth-generated-data-check" {
                nativeBuildInputs = [
                  pklx
                  pkgs.pkl
                  pkgs.alejandra
                ];
                # pklx constructs a reqwest client even for local
                # evaluation; provide the sandbox CA bundle so reqwest does
                # not panic before the offline producer runs.
                SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
                NIX_SSL_CERT_FILE = "${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt";
                portfolioSource = ./website/portfolio.pkl;
                portfolioGenerated = ./website/portfolio.generated.nix;
                visualAuditSource = ./pkl/VisualAudit.fixture.pkl;
                visualAuditModule = ./pkl/VisualAudit.pkl;
                visualAuditGenerated = ./pkl/VisualAudit.fixture.json;
              } ''
                pklx eval "$portfolioSource" > "$TMPDIR/portfolio.generated.nix"
                tail -n +2 "$portfolioGenerated" > "$TMPDIR/portfolio.expected.nix"
                alejandra "$TMPDIR/portfolio.generated.nix" "$TMPDIR/portfolio.expected.nix"
                cmp -s "$TMPDIR/portfolio.generated.nix" "$TMPDIR/portfolio.expected.nix"
                cp "$visualAuditModule" "$TMPDIR/VisualAudit.pkl"
                cp "$visualAuditSource" "$TMPDIR/VisualAudit.fixture.pkl"
                (cd "$TMPDIR" && pkl eval -f json VisualAudit.fixture.pkl) > "$TMPDIR/VisualAudit.fixture.json"
                cmp -s "$TMPDIR/VisualAudit.fixture.json" "$visualAuditGenerated"
                touch "$out"
              '';

            portfolio-manifests-json-shape =
              pkgs.runCommand "plinth-portfolio-manifests-json-shape" {
                nativeBuildInputs = [pkgs.jq];
              } ''
                test "$(jq -r type ${portfolioManifestsJson})" = array
                touch "$out"
              '';

            plinth-module-eval = import ./modules/plinth-module-eval.nix {
              inherit (inputs) self nixpkgs;
              inherit pkgs;
            };

            build-contract-version-check = pkgs.runCommand "plinth-build-contract-version-check" {} ''
              test "${pkgs.dioxus-cli.version}" = "${dioxusVersion}"
              test "${wasmBindgenVersion}" = "${wasm-bindgen-cli.version}"
              test "${toolchain.resolvedToolchainManifest.channel}" = "${rustChannel}"
              touch "$out"
            '';

            # Run clippy (and deny all warnings) on the crate source
            plinth-clippy = craneLib.cargoClippy (
              commonArgs
              // {
                inherit cargoArtifacts;
                cargoClippyExtraArgs = "--all-targets -- --deny warnings";
              }
            );

            # Check formatting
            plinth-fmt = craneLib.cargoFmt commonArgs;

            plinth-desktop-clippy = craneLib.cargoClippy (desktopArgs
              // {
                cargoArtifacts = desktopArtifacts;
                cargoClippyExtraArgs = "--all-targets -- --deny warnings";
              });
            plinth-desktop-test = craneLib.cargoTest (desktopArgs
              // {
                cargoArtifacts = desktopArtifacts;
              });

            # Run cargo tests against a sandbox-local Postgres instance.
            plinth-test = craneLib.cargoTest (
              commonArgs
              // baseLinkerConfig
              // {
                inherit cargoArtifacts;
                # node runs the lightbox interaction-script harness test; git
                # backs the plinth-progress `draft` tests.
                nativeBuildInputs = commonArgs.nativeBuildInputs ++ [postgresqlWithPgvector pkgs.nodejs pkgs.git];
                cargoTestExtraArgs = "--workspace --all-targets -- --test-threads=1";
                preCheck = ''
                  export PGDATA="$TMPDIR/pgdata"
                  export PGHOST="$TMPDIR/pgsocket"
                  export DATABASE_URL="postgres://$(id -un)@localhost/plinth?host=$PGHOST"
                  # Site-check unit tests use loopback wiremock servers.  Keep
                  # them local even when the builder environment provides an
                  # outbound HTTP proxy.
                  export NO_PROXY="''${NO_PROXY:-},127.0.0.1,localhost"
                  export no_proxy="$NO_PROXY"
                  unset HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy

                  mkdir -p "$PGHOST"
                  initdb -D "$PGDATA" --auth=trust --no-locale --encoding=UTF8
                  pg_ctl -D "$PGDATA" -l "$TMPDIR/postgres.log" -o "-k $PGHOST" start
                  createdb -h "$PGHOST" plinth
                  psql -h "$PGHOST" -d plinth -v ON_ERROR_STOP=1 -c "CREATE EXTENSION IF NOT EXISTS vector"
                '';
                postCheck = ''
                  pg_ctl -D "$PGDATA" stop
                '';
              }
            );

            # Verify wasm-bindgen-cli version matches Cargo.lock
            wasm-bindgen-version-check = pkgs.runCommand "wasm-bindgen-version-check" {} ''
              LOCK_VERSION=$(${pkgs.python3}/bin/python3 -c "
              import json, sys
              with open('${./Cargo.lock}') as f:
                  content = f.read()
              # Parse TOML manually — find wasm-bindgen version (not wasm-bindgen-cli)
              in_pkg = False
              for line in content.split('\n'):
                  if line.strip() == '[[package]]':
                      in_pkg = True
                      pkg_name = None
                      pkg_version = None
                  elif in_pkg and line.startswith('name = '):
                      pkg_name = line.split('\"')[1]
                  elif in_pkg and line.startswith('version = '):
                      pkg_version = line.split('\"')[1]
                      if pkg_name == 'wasm-bindgen':
                          print(pkg_version)
                          sys.exit(0)
                      in_pkg = True
              print('NOT_FOUND')
              ")
              FLAKE_VERSION="${wasmBindgenVersion}"
              if [ "$LOCK_VERSION" != "$FLAKE_VERSION" ]; then
                echo ""
                echo "ERROR: wasm-bindgen version mismatch!"
                echo "  Cargo.lock has: $LOCK_VERSION"
                echo "  flake.nix has:  $FLAKE_VERSION"
                echo ""
                echo "To fix: update wasmBindgenVersion in flake.nix to \"$LOCK_VERSION\""
                echo "        then update the SRI hashes (build will show expected hash on first failure)."
                echo ""
                exit 1
              fi
              echo "wasm-bindgen version check passed: $FLAKE_VERSION"
              mkdir -p $out
            '';
            inherit website;
            website-markers = websiteMarkers;
            site-checks-modules = siteChecksModuleMarkers;
            visual-audit-helper-markers = visualAuditHelperMarkers;
            broker-site-markers = brokerSiteMarkers;

            # Dioxus CLI version cordon (build-time): fail CI when a manual
            # flake.lock edit drifts the pinned nixpkgs past the dioxus-cli
            # version gate. The eval-time assert above never fires because
            # cache-pin owns the nixpkgs input revision.
            cache-pin-current = pkgs.runCommand "plinth-cache-pin-current" {} ''
              echo "check: nixpkgs provides ${pkgs.dioxus-cli.version}; Cargo.lock requires ${dioxusVersion}"
              if [ "${pkgs.dioxus-cli.version}" != "${dioxusVersion}" ]; then
                echo "ERROR: Dioxus CLI drift: Cargo.lock requires ${dioxusVersion}, nixpkgs provides ${pkgs.dioxus-cli.version}." >&2
                echo "Fix: run 'nix run .#cache-pin-update'." >&2
                exit 1
              fi
              touch "$out"
            '';

            # Fail if flake inputs ever point at the retired Codeberg/Codefloe
            # mirrors again (fleet migrated to github.com/caniko/*).
            # sourceUrl package metadata is excluded: informational only, not fetched.
            host-pinning = let
              # Split across literals so this file never matches its own pattern.
              staleHosts = "cod" + "eberg|cod" + "efloe";
            in
              pkgs.runCommand "plinth-host-pinning" {} ''
                if ${pkgs.lib.getExe pkgs.ripgrep} -v "sourceUrl" ${./flake.nix} ${./flake.lock} \
                  | ${pkgs.lib.getExe pkgs.ripgrep} -n "${staleHosts}"; then
                  echo "ERROR: retired forge host in flake inputs:" >&2
                  exit 1
                fi
                if ! ${pkgs.lib.getExe pkgs.jq} -e '
                  all(.nodes[];
                    if .locked.type == "git"
                    then .locked.url | startswith("https://")
                    else true end)
                ' ${./flake.lock}; then
                  echo "ERROR: Git flake inputs must use HTTPS for credential-free CI fetches." >&2
                  exit 1
                fi
                touch $out
              '';
          };

          formatter = pkgs.treefmt.withConfig {
            configFile = ./treefmt.toml;
            runtimeInputs = [rustToolchain pkgs.alejandra];
          };

          packages =
            {
              default = plinth;
              inherit plinth plinth-csr plinth-cli plinth-person plinth-project plinth-progress plinth-company pcomfy plinth-dev plinth-minimal plinth-dioxus-helper;
              progress-example = progressExample;
              inherit docs website site mdbook rustdoc docs-full projectReferencesJson portfolioManifestsJson;
              portfolio-manifest-plinth = portfolioManifestFiles.plinth;
            }
            # The aarch64-linux target is a Linux-hosted cross build (glibc
            # cannot be built from Darwin); expose it only on Linux hosts.
            // lib.optionalAttrs (system == "x86_64-linux") {
              "plinth-aarch64-linux" = crossPackageSet."plinth-aarch64-linux";
            };

          apps.default = {
            type = "app";
            program = "${plinth}/bin/plinth-server";
          };
          apps.plinth-company = {
            type = "app";
            program = "${plinth-company}/bin/plinth-company";
          };
          apps.deploy-pages = projectSiteLib.mkDeployPagesApp {
            domain = "plinth.tartanoglu.com";
          };
          apps.push-flake-inputs = inputs.harbor-rs.lib.mkAtticPush {
            inherit pkgs;
            adapter = inputs.harbor-rs.lib.mkAdapter {
              attic = {
                endpoint = "https://attic.candee.baby";
                cache = "canix";
              };
            };
            flake = ".";
            # Canix consumes these Linux closures (plinth-cli in Home
            # Manager, plinth-project through the site registry, and the
            # aarch64 server on thething). Release deps and the pinned
            # Dioxus/wasm-bindgen tools keep dependent rebuilds substitutable.
            paths = lib.optionals (system == "x86_64-linux") [
              plinth-cli
              plinth-project
              crossPackageSet."plinth-aarch64-linux"
              cargoArtifactsRelease
              wasm-bindgen-cli
              pkgs.dioxus-cli
            ];
          };

          devShells.codegen = pkgs.mkShell {
            packages = [
              pklx
              pkgs.pkl
              pkgs.alejandra
            ];
          };

          devShells.company-tests = craneLib.devShell {
            packages =
              [pkgs.nodejs pkgs.pkg-config pkgs.openssl]
              ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [pkgs.chromium pkgs.xvfb-run];
            shellHook = lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
              export CHROMIUM_PATH=${pkgs.chromium}/bin/chromium
            '';
          };

          devShells.default = craneLib.devShell {
            # Keep the shell independent from release derivations.  Pulling
            # `plinth` through inputsFrom realizes the entire server/WASM
            # closure before an interactive shell (and before generators
            # such as the checked-in Pkl artifacts) can start.
            packages =
              [
                # Dioxus development server with hot reload
                pkgs.dioxus-cli
                pkgs.treefmt
                pkgs.alejandra
                # Tailwind CSS for styling (v4)
                pkgs.tailwindcss_4
                # Postgres with pgvector for local development
                postgresqlWithPgvector
                pkgs.sqlx-cli
                # wasm-bindgen-cli
                wasm-bindgen-cli
                # Shared harbor-rs compiler-cache wrapper for interactive builds.
                buildCache.wrapper
                # OpenSSL for reqwest/other crates
                pkgs.pkg-config
                pkgs.openssl
                pkgs.onnxruntime
                # libclang for bindgen-based dependencies
                pkgs.llvmPackages.libclang.lib
                # mdBook for documentation development
                pkgs.mdbook
                plinth-project
                plinth-company
                # nix-pklx for Pkl-based portfolio evaluation
                pklx
                # Pkl compiler for the checked-in visual-audit fixture
                pkgs.pkl
              ]
              ++ lib.optionals pkgs.stdenv.hostPlatform.isLinux [
                # Mold linker for faster linking
                pkgs.mold
                pkgs.clang
                # Node.js + Chromium for Playwright E2E tests (nixpkgs does
                # not provide chromium on darwin)
                pkgs.nodejs
                pkgs.chromium
              ];

            LIBCLANG_PATH = "${pkgs.llvmPackages.libclang.lib}/lib";
            ORT_LIB_LOCATION = "${pkgs.onnxruntime}/lib";
            ORT_PREFER_DYNAMIC_LINK = "1";
            CHROMIUM_PATH =
              if pkgs.stdenv.hostPlatform.isLinux
              then "${pkgs.chromium}/bin/chromium"
              else "/nonexistent";
            PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD = "1";

            shellHook = ''
              export RUSTC_WRAPPER="${buildCache.wrapperPath}"
              export SCCACHE_DIR="''${SCCACHE_DIR:-$PWD/.cache/sccache}"
              export CARGO_INCREMENTAL=0
              export PGDATA="$PWD/.dev-pgdata"
              export PGHOST="$PWD/.dev-pgsocket"
              export DATABASE_URL="postgres://$(id -un)@localhost/plinth?host=$PGHOST"

              echo "Dioxus development environment loaded"
              echo "Run: dx serve --web --fullstack"
              echo "Local Postgres: ./scripts/dev-db.sh start|stop|reset"
              echo ""
              echo "Documentation: cd docs && mdbook serve"
            '';
          };
        };
    in {
      inherit systems;

      imports = [
        inputs.flake-parts.flakeModules.partitions
        inputs.nix-cache-pin.flakeModules.default
      ];

      # Dioxus CLI version cordon: plinth asserts at eval time that
      # pkgs.dioxus-cli matches the dioxus version in Cargo.lock. Pin the
      # nixpkgs input to the newest revision whose dioxus-cli matches this
      # workspace's Cargo.lock, so the assert passes by construction.
      # Run `nix run .#cache-pin-update` after bumping dioxus.
      cache-pin.nixpkgs = inputs.nixpkgs.legacyPackages.x86_64-linux;
      cache-pin.pins.dioxus = {
        packages = ["dioxus-cli"];
        inputName = "nixpkgs";
        attrPrefix = "pkgs";
        pythonPackages = null;
        versionConstraints."dioxus-cli" = {
          target = "= ${dioxusVersion}";
        };
      };

      # Transpose perSystem.lib into the flake's lib.<system> output, which
      # downstream consumers (nix-article, tzu, nix-provenance, ...) use
      # via `plinth.lib.${system}.mkProjectSite` and `.mkDeployPagesApp`.
      transposition.lib = {
        adHoc = true;
      };

      flake = {
        # NixOS module for declarative deployment
        nixosModules.default = import ./modules/plinth.nix;
        nixosModules.plinth = import ./modules/plinth.nix;
        nixosModules.site-checks = import ./modules/site-checks-nixos.nix;

        homeModules.site-checks = import ./modules/site-checks-home.nix;

        # Overlay for downstream users to access pre-built packages
        # For custom builds, import the flake and use buildPlinth directly
        overlays.default = final: _prev: {
          inherit
            (inputs.self.packages.${final.stdenv.hostPlatform.system})
            plinth
            plinth-csr
            plinth-cli
            plinth-person
            plinth-project
            plinth-progress
            plinth-company
            pcomfy
            plinth-dev
            plinth-minimal
            ;
          plinth-dioxus-helper = inputs.self.packages.${final.stdenv.hostPlatform.system}.plinth-dioxus-helper;
        };
        crossPackages."x86_64-linux"."aarch64-linux".plinth = inputs.self.packages."x86_64-linux"."plinth-aarch64-linux";
      };

      partitions.dev = {
        extraInputsFlake = ./dev;
        module = {inputs, ...}: {
          perSystem = {system, ...}: let
            ps = mkPerSystem {
              inherit system;
              extraInputs = inputs;
            };
          in {
            inherit (ps) checks formatter devShells;
          };
        };
      };
      partitionedAttrs = {
        checks = "dev";
        devShells = "dev";
        formatter = "dev";
      };

      perSystem = {system, ...}: let
        ps = mkPerSystem {inherit system;};
      in {
        inherit (ps) lib packages apps;
      };
    });
}
