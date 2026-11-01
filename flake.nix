{
  description = "Crews overlay flake";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?ref=nixos-unstable";
  };

  outputs = { self, nixpkgs, ... }: let
    pkgsFor = system: nixpkgs.legacyPackages.${system};
    systems = ["x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin"];
    forAllSystems = f: nixpkgs.lib.genAttrs systems (system: f (pkgsFor system) system);
  in
  {
    packages = forAllSystems (pkgs: system: {
      crews = pkgs.callPackage ./package.nix {};
      default = self.packages.${system}.crews;
    });
    overlays = {
      crews = import ./.;
      default = self.overlays.crews;
    };
  };
}
