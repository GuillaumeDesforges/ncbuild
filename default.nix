{
  pkgs ? import <nixpkgs> { },
}:

pkgs.rustPlatform.buildRustPackage rec {
  pname = "ncbuild";
  version = "0.1.0";
  src = ./.;
  cargoHash = "sha256-JVVRkN7svSskJiGtYysk/Yx+5E99uX/WmSoJHRB3xt8=";
}
