{ pkgs ? import <nixpkgs> { }, version ? "0.2.0" }:

let
  src = pkgs.lib.cleanSource ../..;
in
pkgs.rustPlatform.buildRustPackage {
  pname = "wt-tarmac";
  inherit version src;

  cargoLock.lockFile = ./../../Cargo.lock;
  doCheck = false;

  nativeBuildInputs = with pkgs; [ pkg-config ];
  buildInputs = with pkgs; [ gtk4 libadwaita ];

  buildPhase = ''
    runHook preBuild
    cargo build --release --locked --package wt-tarmac
    runHook postBuild
  '';

  installPhase = ''
    runHook preInstall
    install -Dm755 target/release/wt-tarmac $out/bin/wt-tarmac
    install -Dm644 ${src}/packaging/desktop/io.github.pixtolero.wt_tarmac.desktop $out/share/applications/io.github.pixtolero.wt_tarmac.desktop
    install -Dm644 ${src}/packaging/icons/io.github.pixtolero.wt_tarmac.svg $out/share/icons/hicolor/scalable/apps/io.github.pixtolero.wt_tarmac.svg
    install -Dm644 ${src}/LICENSE $out/share/licenses/wt-tarmac/LICENSE
    runHook postInstall
  '';

  meta = with pkgs.lib; {
    description = "War Thunder skin manager for Linux";
    homepage = "https://github.com/pixtolero/wt-tarmac";
    license = licenses.mit;
    mainProgram = "wt-tarmac";
    platforms = platforms.linux;
  };
}
