{
  description = "uxivil - a Rust desktop shell for Wayland compositors";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    rust-overlay.inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; };
      rust = pkgs.rust-bin.stable.latest.default.override {
        extensions = [ "rust-src" "rust-analyzer" "clippy" "rustfmt" ];
      };
      runtimeLibs = with pkgs; [
        wayland libxkbcommon vulkan-loader libGL
        fontconfig freetype
        gtk4 libadwaita gtk4-layer-shell glib gobject-introspection
      ];
      tools = with pkgs; [ hyprpicker grim slurp wl-clipboard wtype curl weston ];
    in {
      devShells.${system}.default = pkgs.mkShell {
        packages = [ rust pkgs.pkg-config pkgs.cargo-watch pkgs.wrapGAppsHook4 ] ++ runtimeLibs ++ tools;
        XDG_DATA_DIRS = "${pkgs.gtk4}/share/gsettings-schemas/${pkgs.gtk4.name}:${pkgs.libadwaita}/share/gsettings-schemas/${pkgs.libadwaita.name}:$XDG_DATA_DIRS";
        LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
        RUST_LOG = "uxivil=debug";
      };
    };
}
