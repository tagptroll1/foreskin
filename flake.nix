{
  description = "Foreskin - Factorio production flowchart planner (Rust port of Foreman2)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" ];
      forAll = f: nixpkgs.lib.genAttrs systems (s: f nixpkgs.legacyPackages.${s});

      # winit/glow dlopen these at runtime; NixOS has no global lib path.
      runtimeLibs =
        pkgs: with pkgs; [
          wayland
          libxkbcommon
          libGL
          vulkan-loader
          xorg.libX11
          xorg.libXcursor
          xorg.libXi
          xorg.libXrandr
        ];
      # cmake + C++ compiler: HiGHS (LP solver) builds from source via cargo.
      buildTools = pkgs: with pkgs; [
        cmake
        pkg-config
        clang
      ];
    in
    {
      packages = forAll (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "foreskin";
          version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = buildTools pkgs ++ [ pkgs.makeWrapper ];
          env.LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
          # Tests run in the checks / devShell, not twice here.
          doCheck = false;
          postInstall = ''
            mkdir -p $out/share/foreskin
            cp -r assets/. $out/share/foreskin/
            wrapProgram $out/bin/foreskin \
              --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)}
          '';
          meta.mainProgram = "foreskin";
        };
      });

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          packages =
            with pkgs;
            [
              cargo
              rustc
              clippy
              rustfmt
              rust-analyzer
            ]
            ++ buildTools pkgs;
          LIBCLANG_PATH = "${pkgs.libclang.lib}/lib";
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}
