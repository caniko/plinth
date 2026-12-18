{
  description = "Plinth development inputs (nix-pklx for generated-data check and codegen/default devShells)";

  inputs = {
    nixpkgs-dev.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

    nix-pklx = {
      url = "github:caniko/nix-pklx/trunk";
      inputs.nixpkgs.follows = "nixpkgs-dev";
    };
  };

  outputs = _: {};
}
